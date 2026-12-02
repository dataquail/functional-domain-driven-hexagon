use cqrs::{Dispatcher, DispatcherOptions, handler, handlers_of};
use kernel::ddd::UserId;
use organization_domain::ports::acl::platform_roles_acl::PlatformRoles;
use organization_imports::role_access_queries::{FindUserRolesQuery, UserRolesView};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::acl_live::PlatformRolesLive;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

cqrs::query_group! {
    struct StubRoleQueries;
    struct StubRoleHandlers {
        find_user_roles: FindUserRolesQuery,
    }
}

fn platform_roles(roles: &[&str]) -> PlatformRolesLive<StubRoleQueries> {
    let roles: Vec<String> = roles.iter().map(|role| (*role).to_owned()).collect();
    PlatformRolesLive::new(Dispatcher::new(
        handlers_of(StubRoleHandlers {
            find_user_roles: handler(move |query: FindUserRolesQuery| {
                let roles = roles.clone();
                async move {
                    Ok(UserRolesView {
                        user_id: query.user_id,
                        roles,
                    })
                }
            }),
        }),
        DispatcherOptions::new(),
    ))
}

#[tokio::test]
async fn reports_true_when_the_role_module_lists_super_admin() {
    assert_eq!(
        platform_roles(&["super_admin"])
            .is_super_admin(USER)
            .await
            .unwrap(),
        true
    );
}

#[tokio::test]
async fn reports_false_when_the_caller_holds_no_platform_roles() {
    assert_eq!(
        platform_roles(&[]).is_super_admin(USER).await.unwrap(),
        false
    );
}

#[tokio::test]
async fn reports_false_for_a_platform_role_that_is_not_super_admin() {
    assert_eq!(
        platform_roles(&["some_other_role"])
            .is_super_admin(USER)
            .await
            .unwrap(),
        false
    );
}
