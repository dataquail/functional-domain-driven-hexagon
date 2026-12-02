use authz::{BoxCheck, check_fn};
use kernel::ports::{AppAuthz, CurrentUser};

use crate::policies::is_member_policy::UserOrganizationLookup;
use crate::queries::find_organization_by_id::query::OrganizationByIdView;

/// Is the caller an admin of the organization? Gates managing the roster; plain membership is
/// not enough.
pub fn is_org_admin_check(
    is_admin: UserOrganizationLookup,
) -> BoxCheck<AppAuthz, OrganizationByIdView> {
    check_fn(
        move |caller: &CurrentUser, organization: &OrganizationByIdView| {
            is_admin(caller.user_id, organization.organization_id)
        },
    )
}
