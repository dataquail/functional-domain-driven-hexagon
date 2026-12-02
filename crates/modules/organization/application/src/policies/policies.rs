use std::sync::Arc;

use authz::{PolicyContribution, Resource, ScopedResource, UnscopedResource, any_of};
use cqrs::Dispatcher;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, AppAuthz};
use organization_domain::ports::acl::platform_roles_acl::PlatformRoles;

use crate::policies::is_member_policy::{UserOrganizationLookup, is_member_check};
use crate::policies::is_org_admin_policy::is_org_admin_check;
use crate::policies::is_org_super_admin_policy::{into_check_failure, is_org_super_admin_check};
use crate::queries::OrganizationQueryGroup;
use crate::queries::find_membership::policy_query::FindMembershipQuery;
use crate::queries::find_organization_by_id::query::OrganizationByIdView;
use crate::queries::find_user_organization_roles::policy_query::FindUserOrganizationRolesQuery;

/// One organization, by id: `read` for any member, `update` (the roster) for its admins, and
/// `delete` for super-admins only, since tombstoning an organization is a platform operation.
pub struct OrganizationResource;

impl Resource for OrganizationResource {
    const NAME: &'static str = "organization";
}

impl ScopedResource for OrganizationResource {
    type Id = OrganizationId;
    type Loaded = OrganizationByIdView;
}

/// Every organization: the super-admin listing, which names no organization to resolve.
pub struct OrganizationCollectionResource;

impl Resource for OrganizationCollectionResource {
    const NAME: &'static str = "organizationCollection";
}

impl UnscopedResource for OrganizationCollectionResource {}

/// The organization role that confers authority over an organization.
const ORG_ADMIN_ROLE: &str = "admin";

fn is_member_lookup(queries: Dispatcher<OrganizationQueryGroup>) -> UserOrganizationLookup {
    Arc::new(move |user_id, organization_id| {
        let answer = queries.execute(FindMembershipQuery {
            user_id,
            organization_id,
        });
        Box::pin(async move {
            answer
                .await
                .map(|view| view.is_member)
                .map_err(into_check_failure)
        })
    })
}

fn is_org_admin_lookup(queries: Dispatcher<OrganizationQueryGroup>) -> UserOrganizationLookup {
    Arc::new(move |user_id, organization_id| {
        let answer = queries.execute(FindUserOrganizationRolesQuery {
            user_id,
            organization_id,
        });
        Box::pin(async move {
            answer
                .await
                .map(|view| view.roles.iter().any(|role| role == ORG_ADMIN_ROLE))
                .map_err(into_check_failure)
        })
    })
}

/// This module's policies. Super-admin comes from the role module through the `PlatformRoles`
/// port; membership and organization roles from this module's own queries, dispatched through
/// its own surface — never the app-wide bus, which would make the module depend on itself.
pub fn organization_policies(
    platform_roles: Arc<dyn PlatformRoles>,
    organization_queries: Dispatcher<OrganizationQueryGroup>,
) -> PolicyContribution<AppAuthz> {
    let super_admin =
        || is_org_super_admin_check::<OrganizationByIdView>(Arc::clone(&platform_roles));
    PolicyContribution::new()
        .scoped::<OrganizationResource>(
            Action::Read,
            any_of(vec![
                super_admin(),
                is_member_check(is_member_lookup(organization_queries.clone())),
            ]),
        )
        .scoped::<OrganizationResource>(
            Action::Update,
            any_of(vec![
                super_admin(),
                is_org_admin_check(is_org_admin_lookup(organization_queries)),
            ]),
        )
        .scoped::<OrganizationResource>(Action::Delete, super_admin())
        .unscoped::<OrganizationCollectionResource>(
            Action::Read,
            is_org_super_admin_check(Arc::clone(&platform_roles)),
        )
}
