use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use role_domain::ports::repositories::roles_repository::RolesRepository;
use role_domain::roles::role_value_object::RoleValueObject::SuperAdmin;
use role_domain::roles::root_ops;
use role_domain::roles::specification::for_user;
use uuid::Uuid;

use super::repository_fake::RolesRepositoryFake;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

#[tokio::test]
async fn find_one_returns_none_for_a_previously_unseen_user() {
    let repository = RolesRepositoryFake::new();

    assert_eq!(repository.find_one(&for_user(USER)).await.unwrap(), None);
}

#[tokio::test]
async fn round_trips_a_saved_aggregate_via_find_one() {
    let repository = RolesRepositoryFake::new();
    let granted = root_ops::grant(&root_ops::empty(USER), SuperAdmin).unwrap();

    repository.upsert_one(&granted.roles).await.unwrap();

    let fetched = repository.find_one(&for_user(USER)).await.unwrap().unwrap();
    assert_eq!(fetched.roles, vec![SuperAdmin]);
}
