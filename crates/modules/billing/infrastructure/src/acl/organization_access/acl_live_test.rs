use billing_domain::ports::acl::organization_access_acl::OrganizationAccess;
use billing_imports::organization_access_queries::{
    FindMembershipQuery, FindUserOrganizationRolesQuery, MembershipView, UserOrganizationRolesView,
};
use cqrs::{Dispatcher, DispatcherOptions, handler, handlers_of};
use kernel::ddd::{OrganizationId, UserId};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::acl_live::OrganizationAccessLive;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

cqrs::query_group! {
    struct StubOrganizationQueries;
    struct StubOrganizationHandlers {
        find_membership: FindMembershipQuery,
        find_user_organization_roles: FindUserOrganizationRolesQuery,
    }
}

fn organization_access(
    is_member: bool,
    roles: &[&str],
) -> OrganizationAccessLive<StubOrganizationQueries> {
    let roles: Vec<String> = roles.iter().map(|role| (*role).to_owned()).collect();
    OrganizationAccessLive::new(Dispatcher::new(
        handlers_of(StubOrganizationHandlers {
            find_membership: handler(move |_: FindMembershipQuery| async move {
                Ok(MembershipView { is_member })
            }),
            find_user_organization_roles: handler(move |query: FindUserOrganizationRolesQuery| {
                let roles = roles.clone();
                async move {
                    Ok(UserOrganizationRolesView {
                        user_id: query.user_id,
                        organization_id: query.organization_id,
                        roles,
                    })
                }
            }),
        }),
        DispatcherOptions::new(),
    ))
}

#[tokio::test]
async fn is_member_reflects_the_organization_modules_membership_answer() {
    assert_eq!(
        organization_access(true, &[])
            .is_member(USER, ORG)
            .await
            .unwrap(),
        true
    );
}

#[tokio::test]
async fn is_member_is_false_for_a_non_member() {
    assert_eq!(
        organization_access(false, &[])
            .is_member(USER, ORG)
            .await
            .unwrap(),
        false
    );
}

#[tokio::test]
async fn is_admin_narrows_the_orgs_role_list_to_the_admin_role() {
    assert_eq!(
        organization_access(false, &["admin"])
            .is_admin(USER, ORG)
            .await
            .unwrap(),
        true
    );
}

#[tokio::test]
async fn is_admin_is_false_when_the_caller_holds_no_org_roles() {
    assert_eq!(
        organization_access(false, &[])
            .is_admin(USER, ORG)
            .await
            .unwrap(),
        false
    );
}

#[tokio::test]
async fn is_admin_is_false_for_a_non_admin_org_role() {
    assert_eq!(
        organization_access(false, &["billing_viewer"])
            .is_admin(USER, ORG)
            .await
            .unwrap(),
        false
    );
}

#[tokio::test]
async fn a_member_who_is_not_an_admin_may_read_but_not_mutate() {
    let access = organization_access(true, &[]);

    assert_eq!(access.is_member(USER, ORG).await.unwrap(), true);
    assert_eq!(access.is_admin(USER, ORG).await.unwrap(), false);
}
