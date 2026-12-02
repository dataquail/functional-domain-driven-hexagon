use std::sync::Arc;

use authz::{PolicyContribution, Resource, ScopedResource, any_of};
use billing_domain::ports::acl::organization_access_acl::OrganizationAccess;
use billing_domain::ports::acl::platform_roles_acl::PlatformRoles;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, AppAuthz};

use crate::policies::is_billing_org_admin_policy::is_billing_org_admin_check;
use crate::policies::is_billing_org_member_policy::is_billing_org_member_check;
use crate::policies::is_billing_super_admin_policy::is_billing_super_admin_check;
use crate::policies::resource_resolver::BillingResourceContext;

/// An organization's billing: `read` (the current subscription) for any member, `update`
/// (subscribe, cancel) for its admins; super-admins bypass both. The Stripe webhook has no
/// policy: its signature authenticates it.
pub struct BillingResource;

impl Resource for BillingResource {
    const NAME: &'static str = "billing";
}

impl ScopedResource for BillingResource {
    type Id = OrganizationId;
    type Loaded = BillingResourceContext;
}

pub fn billing_policies(
    platform_roles: Arc<dyn PlatformRoles>,
    organizations: Arc<dyn OrganizationAccess>,
) -> PolicyContribution<AppAuthz> {
    let super_admin = || is_billing_super_admin_check(Arc::clone(&platform_roles));
    PolicyContribution::new()
        .scoped::<BillingResource>(
            Action::Read,
            any_of(vec![
                super_admin(),
                is_billing_org_member_check(Arc::clone(&organizations)),
            ]),
        )
        .scoped::<BillingResource>(
            Action::Update,
            any_of(vec![
                super_admin(),
                is_billing_org_admin_check(organizations),
            ]),
        )
}
