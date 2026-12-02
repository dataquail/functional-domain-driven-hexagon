use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use role_domain::ports::repositories::roles_repository::RolesRepository;
use role_domain::roles::role_value_object::RoleValueObject::SuperAdmin;
use role_domain::roles::root_ops;
use role_infrastructure::repositories::roles::repository_live::RolesRepositoryLive;
use test_support::integration::{integration_database, seed_user};
use uuid::Uuid;

use super::handler::find_user_roles_handler;
use super::policy_query::{FindUserRolesQuery, UserRolesView};

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const TABLES: &[&str] = &["platform.roles", "user.users"];

#[tokio::test]
async fn returns_an_empty_role_array_for_a_user_with_none_granted() {
    let database = integration_database(TABLES).await;
    seed_user(&database, USER.into_uuid(), "member@example.com").await;

    let view = find_user_roles_handler(&database, FindUserRolesQuery { user_id: USER })
        .await
        .unwrap();

    assert_eq!(
        view,
        UserRolesView {
            user_id: USER,
            roles: vec![]
        }
    );
}

#[tokio::test]
async fn returns_the_granted_roles() {
    let database = integration_database(TABLES).await;
    seed_user(&database, USER.into_uuid(), "member@example.com").await;
    let granted = root_ops::grant(&root_ops::empty(USER), SuperAdmin).unwrap();
    RolesRepositoryLive::new(database.clone())
        .upsert_one(&granted.roles)
        .await
        .unwrap();

    let view = find_user_roles_handler(&database, FindUserRolesQuery { user_id: USER })
        .await
        .unwrap();

    assert_eq!(view.roles, vec!["super_admin".to_owned()]);
}
