use std::collections::HashSet;
use std::sync::Arc;

use authz::{AuthzError, HasPermissions, PolicyRegistry, ResourceResolverRegistry};
use cqrs::{Defect, Dispatcher, DispatcherOptions, Failure, handler, handlers_of};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use kernel::ports::{Action, AppAuthz, CurrentUser};
use organization_domain::ports::acl::platform_roles_acl::PlatformRoles;
use organization_infrastructure::acl::platform_roles::acl_fake::PlatformRolesFake;
use uuid::Uuid;

use super::policies::{
    OrganizationCollectionResource, OrganizationResource, organization_policies,
};
use super::resource_resolver::organization_resolver;
use crate::queries::find_all_organizations::query::{FindAllOrganizationsQuery, OrganizationsPage};
use crate::queries::find_membership::policy_query::{FindMembershipQuery, MembershipView};
use crate::queries::find_my_organizations::query::{FindMyOrganizationsQuery, MyOrganizationsView};
use crate::queries::find_organization_by_id::query::{
    FindOrganizationByIdQuery, OrganizationByIdView,
};
use crate::queries::find_organization_memberships::query::FindOrganizationMembershipsQuery;
use crate::queries::find_pending_invitations::query::FindPendingInvitationsQuery;
use crate::queries::find_user_organization_roles::policy_query::{
    FindUserOrganizationRolesQuery, UserOrganizationRolesView,
};
use crate::queries::{OrganizationQueryGroup, OrganizationQueryHandlers};

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const UNKNOWN_ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1112));
const SUPER_ADMIN: UserId = UserId::new(Uuid::from_u128(0x5555_5555_5555_5555_5555_5555_5555_5555));
const ADMIN: UserId = UserId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const MEMBER: UserId = UserId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));
const OUTSIDER: UserId = UserId::new(Uuid::from_u128(0xcccc_cccc_cccc_cccc_cccc_cccc_cccc_cccc));

/// The organization's read side as the policies see it: `ADMIN` and `MEMBER` belong to `ORG`,
/// `ADMIN` holds its admin role, and no other organization exists.
pub(super) fn organization_queries() -> Dispatcher<OrganizationQueryGroup> {
    let members: HashSet<UserId> = HashSet::from([ADMIN, MEMBER]);
    Dispatcher::new(
        handlers_of(OrganizationQueryHandlers {
            find_membership: handler(move |query: FindMembershipQuery| {
                let is_member = query.organization_id == ORG && members.contains(&query.user_id);
                async move { Ok(MembershipView { is_member }) }
            }),
            find_user_organization_roles: handler(
                |query: FindUserOrganizationRolesQuery| async move {
                    let roles = if query.organization_id == ORG && query.user_id == ADMIN {
                        vec!["admin".to_owned()]
                    } else {
                        vec![]
                    };
                    Ok(UserOrganizationRolesView {
                        user_id: query.user_id,
                        organization_id: query.organization_id,
                        roles,
                    })
                },
            ),
            find_organization_by_id: handler(|query: FindOrganizationByIdQuery| async move {
                Ok(
                    (query.organization_id == ORG).then_some(OrganizationByIdView {
                        organization_id: ORG,
                    }),
                )
            }),
            find_organization_memberships: handler(|_: FindOrganizationMembershipsQuery| async {
                Ok(vec![])
            }),
            find_all_organizations: handler(|query: FindAllOrganizationsQuery| async move {
                Ok(OrganizationsPage {
                    organizations: vec![],
                    page: query.page,
                    page_size: query.page_size,
                    total: 0,
                })
            }),
            find_my_organizations: handler(|_: FindMyOrganizationsQuery| async {
                Ok(MyOrganizationsView {
                    organizations: vec![],
                })
            }),
            find_pending_invitations: handler(|_: FindPendingInvitationsQuery| async {
                Ok(vec![])
            }),
        }),
        DispatcherOptions::new(),
    )
}

pub(super) fn permissions() -> HasPermissions<AppAuthz> {
    let queries = organization_queries();
    HasPermissions::new(
        PolicyRegistry::new([organization_policies(
            Arc::new(PlatformRolesFake::with_super_admins([SUPER_ADMIN])),
            queries.clone(),
        )])
        .unwrap(),
        ResourceResolverRegistry::new()
            .register::<OrganizationResource>(organization_resolver(queries))
            .unwrap(),
    )
}

fn caller(user_id: UserId) -> CurrentUser {
    CurrentUser {
        session_id: "session".to_owned(),
        user_id,
    }
}

async fn may(user_id: UserId, action: Action) -> bool {
    match permissions()
        .has_scoped_permissions::<OrganizationResource>(&caller(user_id), action, &ORG)
        .await
    {
        Ok(()) => true,
        Err(AuthzError::Denied(_)) => false,
        Err(other) => panic!("unexpected authorization failure: {other:?}"),
    }
}

#[tokio::test]
async fn read_admits_super_admins_and_members_and_refuses_outsiders() {
    assert_eq!(
        [
            may(SUPER_ADMIN, Action::Read).await,
            may(MEMBER, Action::Read).await,
            may(OUTSIDER, Action::Read).await,
        ],
        [true, true, false]
    );
}

#[tokio::test]
async fn update_admits_super_admins_and_org_admins_but_not_plain_members() {
    assert_eq!(
        [
            may(SUPER_ADMIN, Action::Update).await,
            may(ADMIN, Action::Update).await,
            may(MEMBER, Action::Update).await,
        ],
        [true, true, false]
    );
}

#[tokio::test]
async fn delete_admits_super_admins_only() {
    assert_eq!(
        [
            may(SUPER_ADMIN, Action::Delete).await,
            may(ADMIN, Action::Delete).await
        ],
        [true, false]
    );
}

#[tokio::test]
async fn reading_the_collection_admits_super_admins_only() {
    let permissions = permissions();
    let read = |user_id| {
        let permissions = &permissions;
        async move {
            permissions
                .has_permissions::<OrganizationCollectionResource>(&caller(user_id), Action::Read)
                .await
                .is_ok()
        }
    };

    assert_eq!([read(SUPER_ADMIN).await, read(ADMIN).await], [true, false]);
}

#[tokio::test]
async fn an_unknown_organization_is_missing_rather_than_refused() {
    let outcome = permissions()
        .has_scoped_permissions::<OrganizationResource>(
            &caller(SUPER_ADMIN),
            Action::Read,
            &UNKNOWN_ORG,
        )
        .await;

    assert!(matches!(outcome, Err(AuthzError::ResourceMissing(_))));
}

struct DyingPlatformRoles;

#[async_trait::async_trait]
impl PlatformRoles for DyingPlatformRoles {
    async fn is_super_admin(
        &self,
        _user_id: UserId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        Err(Failure::Defect(Defect::msg("role lookup died")))
    }
}

#[tokio::test]
async fn a_lookup_that_dies_fails_the_check_as_a_defect_not_as_unavailable() {
    let queries = organization_queries();
    let permissions = HasPermissions::new(
        PolicyRegistry::new([organization_policies(
            Arc::new(DyingPlatformRoles),
            queries.clone(),
        )])
        .unwrap(),
        ResourceResolverRegistry::new()
            .register::<OrganizationResource>(organization_resolver(queries))
            .unwrap(),
    );

    let outcome = permissions
        .has_scoped_permissions::<OrganizationResource>(&caller(OUTSIDER), Action::Read, &ORG)
        .await;

    assert!(matches!(
        outcome,
        Err(AuthzError::CheckFailure(Failure::Defect(_)))
    ));
}
