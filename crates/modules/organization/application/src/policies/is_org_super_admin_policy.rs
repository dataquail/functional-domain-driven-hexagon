use std::sync::Arc;

use authz::{BoxCheck, caller_check};
use cqrs::Failure;
use kernel::ddd::PersistenceUnavailable;
use kernel::ports::{AppAuthz, CurrentUser};
use organization_domain::ports::acl::platform_roles_acl::PlatformRoles;

/// A check can only fail with `PersistenceUnavailable`, so a defect behind a lookup surfaces as
/// one, logged as the defect it was.
pub fn into_check_failure(failure: Failure<PersistenceUnavailable>) -> PersistenceUnavailable {
    match failure {
        Failure::Expected(unavailable) => unavailable,
        Failure::Defect(defect) => {
            tracing::error!(%defect, "authorization lookup defect");
            PersistenceUnavailable::new(defect.to_string())
        }
    }
}

/// The super-admin bypass, asked of the role module through this module's own port. A caller
/// check, so one value serves the scoped `organization` and the unscoped collection.
pub fn is_org_super_admin_check<R: Send + Sync + ?Sized + 'static>(
    platform_roles: Arc<dyn PlatformRoles>,
) -> BoxCheck<AppAuthz, R> {
    caller_check(move |caller: &CurrentUser| {
        let platform_roles = Arc::clone(&platform_roles);
        let user_id = caller.user_id;
        Box::pin(async move {
            platform_roles
                .is_super_admin(user_id)
                .await
                .map_err(into_check_failure)
        })
    })
    .for_resource::<R>()
}
