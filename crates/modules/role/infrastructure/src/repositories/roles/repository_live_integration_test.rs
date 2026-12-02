use database::Database;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use role_domain::ports::repositories::roles_repository::RolesRepository;
use role_domain::roles::role_value_object::RoleValueObject::SuperAdmin;
use role_domain::roles::root_ops;
use role_domain::roles::specification::for_user;
use test_support::integration::{integration_database, seed_user};
use uuid::Uuid;

use super::repository_live::RolesRepositoryLive;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const TABLES: &[&str] = &["platform.roles", "user.users"];

// platform.roles references user.users, so every test seeds the user row first.
async fn repository() -> (Database, RolesRepositoryLive) {
    let database = integration_database(TABLES).await;
    seed_user(&database, USER.into_uuid(), "alice@example.com").await;
    (database.clone(), RolesRepositoryLive::new(database))
}

#[tokio::test]
async fn find_one_returns_none_when_no_rows_exist() {
    let (_, repository) = repository().await;

    assert_eq!(repository.find_one(&for_user(USER)).await.unwrap(), None);
}

#[tokio::test]
async fn persists_granted_roles_and_round_trips_via_find_one() {
    let (_, repository) = repository().await;
    let granted = root_ops::grant(&root_ops::empty(USER), SuperAdmin).unwrap();

    repository.upsert_one(&granted.roles).await.unwrap();

    let fetched = repository.find_one(&for_user(USER)).await.unwrap().unwrap();
    assert_eq!(fetched.roles, vec![SuperAdmin]);
}

#[tokio::test]
async fn replaces_existing_rows_when_an_aggregate_revokes_a_role() {
    let (_, repository) = repository().await;
    let granted = root_ops::grant(&root_ops::empty(USER), SuperAdmin).unwrap();
    repository.upsert_one(&granted.roles).await.unwrap();

    let revoked = root_ops::revoke(&granted.roles, SuperAdmin).unwrap();
    repository.upsert_one(&revoked.roles).await.unwrap();

    assert_eq!(repository.find_one(&for_user(USER)).await.unwrap(), None);
}
