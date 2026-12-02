use kernel::ddd::{InvitationId, OrganizationId, UserId};
use organization_domain::invitation::errors::{InvitationMissingError, InvitationNotFound};
use organization_domain::invitation::root::InvitationRoot;
use organization_domain::invitation::root_ops::{AcceptInput, IssueInput, accept, issue, revoke};
use organization_domain::invitation::specification::{is_open, with_id, with_token};
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::repository_fake::InvitationRepositoryFake;

const INVITATION: InvitationId =
    InvitationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const USER: UserId = UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);

fn seed() -> InvitationRoot {
    issue(IssueInput {
        id: INVITATION,
        organization_id: ORG,
        invitee_email: "alice@example.com".to_owned(),
        token: "tok-abc".to_owned(),
        expires_at: datetime!(2026-01-08 00:00 UTC),
        now: NOW,
    })
    .invitation
}

#[tokio::test]
async fn find_one_with_id_round_trips_an_inserted_invitation() {
    let repository = InvitationRepositoryFake::new();
    repository.insert_one(&seed()).await.unwrap();

    let found = repository
        .find_one(&with_id(INVITATION))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((found.id, found.token.as_str()), (INVITATION, "tok-abc"));
}

#[tokio::test]
async fn find_one_with_token_returns_the_matching_invitation() {
    let repository = InvitationRepositoryFake::new();
    repository.insert_one(&seed()).await.unwrap();

    let found = repository
        .find_one(&with_token("tok-abc"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.id, INVITATION);
}

#[tokio::test]
async fn find_one_returns_null_when_no_row_matches_absence_is_not_an_error() {
    let repository = InvitationRepositoryFake::new();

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
async fn find_one_is_open_narrows_to_open_invitations() {
    let repository = InvitationRepositoryFake::new();
    repository.insert_one(&seed()).await.unwrap();
    let revoked = revoke(&seed(), NOW).unwrap();
    repository.update_one(&revoked.invitation).await.unwrap();

    assert_eq!(repository.find_one(&is_open()).await.unwrap(), None);
}

#[tokio::test]
async fn update_persists_state_transitions() {
    let repository = InvitationRepositoryFake::new();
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
    assert!(found.accepted_at.is_some());
}

#[tokio::test]
async fn update_fails_invitation_not_found_when_the_row_is_missing() {
    let repository = InvitationRepositoryFake::new();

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
