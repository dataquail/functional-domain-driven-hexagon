use std::sync::Arc;

use authz::{BoxCheck, caller_check};
use billing_domain::ports::acl::platform_roles_acl::PlatformRoles;
use kernel::ports::{AppAuthz, CurrentUser};

use crate::policies::resource_resolver::BillingResourceContext;

/// The super-admin bypass, asked of the role module through this module's own port.
pub fn is_billing_super_admin_check(
    platform_roles: Arc<dyn PlatformRoles>,
) -> BoxCheck<AppAuthz, BillingResourceContext> {
    caller_check(move |caller: &CurrentUser| {
        let platform_roles = Arc::clone(&platform_roles);
        let user_id = caller.user_id;
        Box::pin(async move { platform_roles.is_super_admin(user_id).await })
    })
    .for_resource::<BillingResourceContext>()
}
