use std::sync::Arc;

use authz::{BoxCheck, check_fn};
use billing_domain::ports::acl::organization_access_acl::OrganizationAccess;
use kernel::ports::{AppAuthz, CurrentUser};

use crate::policies::resource_resolver::BillingResourceContext;

/// May the caller commit the organization to a subscription? Gates subscribe and cancel; which
/// organization role confers that authority is the port adapter's decision.
pub fn is_billing_org_admin_check(
    organizations: Arc<dyn OrganizationAccess>,
) -> BoxCheck<AppAuthz, BillingResourceContext> {
    check_fn(
        move |caller: &CurrentUser, resource: &BillingResourceContext| {
            let organizations = Arc::clone(&organizations);
            let (user_id, organization_id) = (caller.user_id, resource.organization_id);
            Box::pin(async move { organizations.is_admin(user_id, organization_id).await })
        },
    )
}
