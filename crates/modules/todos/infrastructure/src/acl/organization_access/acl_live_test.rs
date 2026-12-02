use std::sync::{Arc, Mutex, PoisonError};

use cqrs::{Defect, Dispatcher, DispatcherOptions, Failure, handler, handlers_of};
use kernel::ddd::{OrganizationId, UserId};
use pretty_assertions::assert_eq;
use todos_domain::ports::acl::organization_access_acl::OrganizationAccess;
use todos_imports::organization_access_queries::{
    FindMembershipQuery, FindUserOrganizationRolesQuery, MembershipView,
};
use uuid::Uuid;

use super::acl_live::OrganizationAccessLive;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

type Seen = Arc<Mutex<Vec<(UserId, OrganizationId)>>>;

cqrs::query_group! {
    struct StubOrganizationQueries;
    struct StubOrganizationHandlers {
        find_membership: FindMembershipQuery,
        find_user_organization_roles: FindUserOrganizationRolesQuery,
    }
}

/// The query this adapter must never reach dies rather than being left out, so "asks exactly one
/// question" is a property the test enforces.
fn organization_access(
    is_member: bool,
    seen: &Seen,
) -> OrganizationAccessLive<StubOrganizationQueries> {
    let seen = Arc::clone(seen);
    OrganizationAccessLive::new(Dispatcher::new(
        handlers_of(StubOrganizationHandlers {
            find_membership: handler(move |query: FindMembershipQuery| {
                seen.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push((query.user_id, query.organization_id));
                async move { Ok(MembershipView { is_member }) }
            }),
            find_user_organization_roles: handler(|_: FindUserOrganizationRolesQuery| async {
                Err(Failure::Defect(Defect::msg(
                    "unexpected query FindUserOrganizationRolesQuery",
                )))
            }),
        }),
        DispatcherOptions::new(),
    ))
}

#[tokio::test]
async fn asks_the_organization_module_about_the_user_org_pair_and_returns_its_answer() {
    let seen = Seen::default();

    let answer = organization_access(true, &seen)
        .is_member(USER, ORG)
        .await
        .unwrap();

    assert_eq!(answer, true);
    assert_eq!(
        *seen.lock().unwrap_or_else(PoisonError::into_inner),
        vec![(USER, ORG)]
    );
}

#[tokio::test]
async fn returns_false_when_the_organization_module_reports_non_membership() {
    let seen = Seen::default();

    assert_eq!(
        organization_access(false, &seen)
            .is_member(USER, ORG)
            .await
            .unwrap(),
        false
    );
}
