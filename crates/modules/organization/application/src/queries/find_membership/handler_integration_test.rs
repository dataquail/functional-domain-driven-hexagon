use kernel::ddd::{OrganizationId, UserId};
use organization_domain::membership::root_ops::{
    CreateInput as MembershipInput, create as membership,
};
use organization_domain::organization::root_ops::{CreateInput, create};
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use organization_infrastructure::repositories::membership::repository_live::MembershipRepositoryLive;
use organization_infrastructure::repositories::organization::repository_live::OrganizationRepositoryLive;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::handler::find_membership_handler;
use super::policy_query::{FindMembershipQuery, MembershipView};

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);

async fn database() -> database::Database {
    let database = integration_database(&[
        "organization.memberships",
        "organization.organizations",
        "user.users",
    ])
    .await;
    seed_user(&database, USER.into_uuid(), "alice@example.com").await;
    OrganizationRepositoryLive::new(database.clone())
        .insert_one(
            &create(CreateInput {
                id: ORG,
                name: "Acme".to_owned(),
                now: NOW,
            })
            .organization,
        )
        .await
        .unwrap();
    database
}

async fn is_member(database: &database::Database) -> MembershipView {
    find_membership_handler(
        database,
        FindMembershipQuery {
            user_id: USER,
            organization_id: ORG,
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn returns_is_member_false_when_no_membership_row_exists() {
    let database = database().await;

    assert_eq!(
        is_member(&database).await,
        MembershipView { is_member: false }
    );
}

#[tokio::test]
async fn returns_is_member_true_once_the_membership_exists() {
    let database = database().await;
    MembershipRepositoryLive::new(database.clone())
        .insert_one(
            &membership(MembershipInput {
                user_id: USER,
                organization_id: ORG,
                now: NOW,
            })
            .membership,
        )
        .await
        .unwrap();

    assert_eq!(
        is_member(&database).await,
        MembershipView { is_member: true }
    );
}
