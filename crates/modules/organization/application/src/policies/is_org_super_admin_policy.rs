use std::sync::Arc;

use authz::{BoxCheck, caller_check};
use kernel::ports::{AppAuthz, CurrentUser};
use organization_domain::ports::acl::platform_roles_acl::PlatformRoles;

/// The super-admin bypass, asked of the role module through this module's own port. A caller
/// check, so one value serves the scoped `organization` and the unscoped collection.
pub fn is_org_super_admin_check<R: Send + Sync + ?Sized + 'static>(
    platform_roles: Arc<dyn PlatformRoles>,
) -> BoxCheck<AppAuthz, R> {
    caller_check(move |caller: &CurrentUser| {
        let platform_roles = Arc::clone(&platform_roles);
        let user_id = caller.user_id;
        Box::pin(async move { platform_roles.is_super_admin(user_id).await })
    })
    .for_resource::<R>()
}
