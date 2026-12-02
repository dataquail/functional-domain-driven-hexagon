use database::Database;
use kernel::ddd::{OrganizationId, Spec, Specification, UserId};
use organization_domain::membership::errors::{MembershipMissingError, MembershipNotFound};
use organization_domain::membership::root::MembershipRoot;
use organization_domain::membership::root_ops::{CreateInput, create};
use organization_domain::membership::specification::{for_organization, for_user};
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use time::macros::datetime;
use uuid::Uuid;

use super::repository_live::MembershipRepositoryLive;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const OTHER_USER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));

fn by_pair(user_id: UserId, organization_id: OrganizationId) -> Specification<MembershipRoot> {
    Spec::and([for_user(user_id), for_organization(organization_id)])
}

fn membership() -> MembershipRoot {
    create(CreateInput {
        user_id: USER,
        organization_id: ORG,
        now: datetime!(2026-01-01 00:00 UTC),
    })
    .membership
}

/// The memberships table references a user and an organization.
async fn repository() -> MembershipRepositoryLive {
    let database = integration_database(&[
        "organization.memberships",
        "organization.organizations",
        "user.users",
    ])
    .await;
    seed_user(&database, USER.into_uuid(), "alice@example.com").await;
    seed_user(&database, OTHER_USER.into_uuid(), "bob@example.com").await;
    seed_organization(&database).await;
    MembershipRepositoryLive::new(database)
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

#[tokio::test]
async fn round_trips_an_inserted_membership() {
    let repository = repository().await;
    repository.insert_one(&membership()).await.unwrap();

    assert_eq!(
        repository.find_one(&by_pair(USER, ORG)).await.unwrap(),
        Some(membership())
    );
}

#[tokio::test]
async fn insert_is_idempotent_second_call_with_same_pk_doesnt_fail() {
    let repository = repository().await;
    repository.insert_one(&membership()).await.unwrap();
    repository.insert_one(&membership()).await.unwrap();

    assert_eq!(
        repository.find_one(&by_pair(USER, ORG)).await.unwrap(),
        Some(membership())
    );
}

#[tokio::test]
async fn find_one_returns_null_for_an_unknown_pair() {
    let repository = repository().await;

    assert_eq!(
        repository
            .find_one(&by_pair(OTHER_USER, ORG))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn delete_removes_the_row_subsequent_find_returns_null() {
    let repository = repository().await;
    repository.insert_one(&membership()).await.unwrap();
    repository.delete_one(USER, ORG).await.unwrap();

    assert_eq!(
        repository.find_one(&by_pair(USER, ORG)).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn delete_fails_membership_not_found_when_no_row_exists() {
    let repository = repository().await;

    assert_eq!(
        repository
            .delete_one(USER, ORG)
            .await
            .unwrap_err()
            .into_expected()
            .ok(),
        Some(MembershipMissingError::MembershipNotFound(
            MembershipNotFound {
                user_id: USER,
                organization_id: ORG
            }
        ))
    );
}
