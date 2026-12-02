use std::sync::Arc;

use auth_domain::ports::acl::platform_roles_acl::PlatformRoles;
use auth_imports::role_access_queries::UserRolesView;
use kernel::ddd::UserId;
use uuid::Uuid;

use super::acl_live::PlatformRolesLive;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

fn holding(roles: &'static [&'static str]) -> PlatformRolesLive {
    PlatformRolesLive::over(Arc::new(move |query| {
        Box::pin(async move {
            Ok(UserRolesView {
                user_id: query.user_id,
                roles: roles.iter().map(|role| (*role).to_owned()).collect(),
            })
        })
    }))
}

#[tokio::test]
async fn reports_true_when_the_role_module_lists_super_admin() {
    assert!(
        holding(&["super_admin"])
            .is_super_admin(USER)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn reports_false_when_the_caller_holds_no_platform_roles() {
    assert!(!holding(&[]).is_super_admin(USER).await.unwrap());
}

#[tokio::test]
async fn reports_false_for_a_platform_role_that_is_not_super_admin() {
    assert!(!holding(&["auditor"]).is_super_admin(USER).await.unwrap());
}
