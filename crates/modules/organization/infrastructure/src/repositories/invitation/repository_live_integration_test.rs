use database::Database;
use kernel::ddd::{InvitationId, OrganizationId, Spec, Specification, UserId};
use organization_domain::invitation::errors::{InvitationMissingError, InvitationNotFound};
use organization_domain::invitation::root::InvitationRoot;
use organization_domain::invitation::root_ops::{
    AcceptInput, IssueInput, ReissueInput, accept, issue, reissue, revoke,
};
use organization_domain::invitation::specification::{
    for_organization, is_open, with_id, with_invitee_email, with_token,
};
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::repository_live::InvitationRepositoryLive;

const INVITATION: InvitationId =
    InvitationId::new(Uuid::from_u128(0x4444_4444_4444_4444_4444_4444_4444_4444));
const SECOND: InvitationId =
    InvitationId::new(Uuid::from_u128(0x4444_4444_4444_4444_4444_4444_4444_4445));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x5555_5555_5555_5555_5555_5555_5555_5555));
const USER: UserId = UserId::new(Uuid::from_u128(0x6666_6666_6666_6666_6666_6666_6666_6666));
const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);
const EXPIRES_AT: OffsetDateTime = datetime!(2026-01-08 00:00 UTC);

fn seed() -> InvitationRoot {
    issue(IssueInput {
        id: INVITATION,
        organization_id: ORG,
        invitee_email: "alice@example.com".to_owned(),
        token: "tok-abc".to_owned(),
        expires_at: EXPIRES_AT,
        now: NOW,
    })
    .invitation
}

fn open_for_alice() -> Specification<InvitationRoot> {
    Spec::and([
        for_organization(ORG),
        with_invitee_email("alice@example.com"),
        is_open(),
    ])
}

/// The invitations table references an organization.
async fn repository() -> InvitationRepositoryLive {
    let database =
        integration_database(&["organization.invitations", "organization.organizations"]).await;
    seed_organization(&database).await;
    InvitationRepositoryLive::new(database)
}

async fn seed_organization(database: &Database) {
    database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, 'Acme', now(), now(), NULL)"#,
            &[&ORG.into_uuid()],
        )
        .await
        .unwrap();
}

fn id_of(found: Option<InvitationRoot>) -> Option<InvitationId> {
    found.map(|invitation| invitation.id)
}

#[tokio::test]
async fn round_trips_an_inserted_invitation_by_id_and_by_token() {
    let repository = repository().await;
    repository.insert_one(&seed()).await.unwrap();

    assert_eq!(
        repository.find_one(&with_id(INVITATION)).await.unwrap(),
        Some(seed())
    );
    assert_eq!(
        id_of(repository.find_one(&with_token("tok-abc")).await.unwrap()),
        Some(INVITATION)
    );
}

#[tokio::test]
async fn find_one_returns_null_for_an_unknown_id_or_token_absence_is_not_an_error() {
    let repository = repository().await;

    assert_eq!(
        repository.find_one(&with_id(INVITATION)).await.unwrap(),
        None
    );
    assert_eq!(
        repository.find_one(&with_token("missing")).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn persists_state_transitions_accept_sets_accepted_at() {
    let repository = repository().await;
    repository.insert_one(&seed()).await.unwrap();
    let accepted = accept(
        &seed(),
        &AcceptInput {
            user_id: USER,
            now: NOW,
        },
    )
    .unwrap();
    repository.update_one(&accepted.invitation).await.unwrap();

    let found = repository
        .find_one(&with_id(INVITATION))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.accepted_at, Some(NOW));
}

#[tokio::test]
async fn persists_a_reissue_rotated_token_and_reset_expiry() {
    let repository = repository().await;
    repository.insert_one(&seed()).await.unwrap();
    let new_expires_at = datetime!(2026-02-01 00:00 UTC);
    let reissued = reissue(
        &seed(),
        ReissueInput {
            token: "tok-rotated".to_owned(),
            expires_at: new_expires_at,
            now: NOW,
        },
    )
    .unwrap();
    repository.update_one(&reissued.invitation).await.unwrap();

    let by_new = repository
        .find_one(&with_token("tok-rotated"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((by_new.id, by_new.expires_at), (INVITATION, new_expires_at));
    assert_eq!(
        repository.find_one(&with_token("tok-abc")).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn update_fails_invitation_not_found_when_the_row_is_missing() {
    let repository = repository().await;

    assert_eq!(
        repository
            .update_one(&seed())
            .await
            .unwrap_err()
            .into_expected()
            .ok(),
        Some(InvitationMissingError::InvitationNotFound(
            InvitationNotFound {
                invitation_id: INVITATION
            }
        ))
    );
}

#[tokio::test]
async fn find_one_compiles_a_composed_spec_org_email_open_to_sql() {
    let repository = repository().await;
    repository.insert_one(&seed()).await.unwrap();

    assert_eq!(
        id_of(repository.find_one(&open_for_alice()).await.unwrap()),
        Some(INVITATION)
    );
}

#[tokio::test]
async fn the_open_variant_is_applied_in_sql_a_revoked_invite_is_excluded() {
    let repository = repository().await;
    repository.insert_one(&seed()).await.unwrap();
    let revoked = revoke(&seed(), NOW).unwrap();
    repository.update_one(&revoked.invitation).await.unwrap();

    assert_eq!(repository.find_one(&open_for_alice()).await.unwrap(), None);
    let all = repository.find_many(&for_organization(ORG)).await.unwrap();
    assert_eq!(all.len(), 1);
    assert!(all.iter().all(|invitation| invitation.revoked_at.is_some()));
}

#[tokio::test]
async fn find_many_for_organization_returns_every_invitation_newest_first() {
    let repository = repository().await;
    repository.insert_one(&seed()).await.unwrap();
    let later = issue(IssueInput {
        id: SECOND,
        organization_id: ORG,
        invitee_email: "bob@example.com".to_owned(),
        token: "tok-bob".to_owned(),
        expires_at: EXPIRES_AT,
        now: datetime!(2026-01-02 00:00 UTC),
    })
    .invitation;
    repository.insert_one(&later).await.unwrap();

    let ids: Vec<InvitationId> = repository
        .find_many(&for_organization(ORG))
        .await
        .unwrap()
        .into_iter()
        .map(|invitation| invitation.id)
        .collect();
    assert_eq!(ids, vec![SECOND, INVITATION]);
}
