use std::collections::HashMap;

use kernel::ddd::{InvitationId, OrganizationId, UserId};
use kernel::testing::FixedClock;
use organization_domain::invitation::root::InvitationRoot;
use organization_domain::invitation::root_ops::{AcceptInput, IssueInput, accept, issue, revoke};
use organization_domain::organization::root_ops::{CreateInput, create};
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use organization_infrastructure::repositories::invitation::repository_live::InvitationRepositoryLive;
use organization_infrastructure::repositories::organization::repository_live::OrganizationRepositoryLive;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::handler::find_pending_invitations_handler;
use super::query::{FindPendingInvitationsQuery, PendingInvitationStatus, PendingInvitationView};

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x5555_5555_5555_5555_5555_5555_5555_5555));
const OTHER_ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));
const USER: UserId = UserId::new(Uuid::from_u128(0x6666_6666_6666_6666_6666_6666_6666_6666));
const ISSUED_AT: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);
const CLOCK_NOW: OffsetDateTime = datetime!(2026-06-01 00:00 UTC);
const FAR_FUTURE: OffsetDateTime = datetime!(2099-01-01 00:00 UTC);
const FAR_PAST: OffsetDateTime = datetime!(2020-01-01 00:00 UTC);

fn invitation(
    id: u128,
    email: &str,
    expires_at: OffsetDateTime,
    organization_id: OrganizationId,
) -> InvitationRoot {
    issue(IssueInput {
        id: InvitationId::new(Uuid::from_u128(id)),
        organization_id,
        invitee_email: email.to_owned(),
        token: format!("tok-{id}"),
        expires_at,
        now: ISSUED_AT,
    })
    .invitation
}

async fn database() -> database::Database {
    let database =
        integration_database(&["organization.invitations", "organization.organizations"]).await;
    let organizations = OrganizationRepositoryLive::new(database.clone());
    for (id, name) in [(ORG, "Acme"), (OTHER_ORG, "Other")] {
        organizations
            .insert_one(
                &create(CreateInput {
                    id,
                    name: name.to_owned(),
                    now: ISSUED_AT,
                })
                .organization,
            )
            .await
            .unwrap();
    }
    database
}

async fn pending(database: &database::Database) -> Vec<PendingInvitationView> {
    find_pending_invitations_handler(
        database,
        &FixedClock::at(CLOCK_NOW),
        FindPendingInvitationsQuery {
            organization_id: ORG,
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn returns_only_open_invitations_tagged_pending_vs_expired() {
    let database = database().await;
    let repository = InvitationRepositoryLive::new(database.clone());
    let to_revoke = invitation(3, "gone@example.com", FAR_FUTURE, ORG);
    let to_accept = invitation(4, "in@example.com", FAR_FUTURE, ORG);
    for seeded in [
        invitation(1, "live@example.com", FAR_FUTURE, ORG),
        invitation(2, "lapsed@example.com", FAR_PAST, ORG),
        to_revoke.clone(),
        to_accept.clone(),
        invitation(5, "other@example.com", FAR_FUTURE, OTHER_ORG),
    ] {
        repository.insert_one(&seeded).await.unwrap();
    }
    repository
        .update_one(&revoke(&to_revoke, ISSUED_AT).unwrap().invitation)
        .await
        .unwrap();
    let accepted = accept(
        &to_accept,
        &AcceptInput {
            user_id: USER,
            now: ISSUED_AT,
        },
    )
    .unwrap();
    repository.update_one(&accepted.invitation).await.unwrap();

    let status_by_email: HashMap<String, PendingInvitationStatus> = pending(&database)
        .await
        .into_iter()
        .map(|view| (view.invitee_email, view.status))
        .collect();
    assert_eq!(
        status_by_email,
        HashMap::from([
            (
                "live@example.com".to_owned(),
                PendingInvitationStatus::Pending
            ),
            (
                "lapsed@example.com".to_owned(),
                PendingInvitationStatus::Expired
            ),
        ])
    );
}

#[tokio::test]
async fn returns_an_empty_list_for_an_org_with_no_open_invitations() {
    let database = database().await;

    assert_eq!(pending(&database).await, vec![]);
}
