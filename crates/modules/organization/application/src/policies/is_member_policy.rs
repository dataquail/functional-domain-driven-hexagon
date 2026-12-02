use std::sync::Arc;

use authz::{BoxCheck, check_fn};
use futures::future::BoxFuture;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, UserId};
use kernel::ports::{AppAuthz, CurrentUser};

use crate::queries::find_organization_by_id::query::OrganizationByIdView;

/// A question about one user's standing inside one organization. Memberships and organization
/// roles are this module's own data, so the answer comes from its own policy queries rather than
/// a port.
pub type UserOrganizationLookup = Arc<
    dyn Fn(
            UserId,
            OrganizationId,
        ) -> BoxFuture<'static, Result<bool, Failure<PersistenceUnavailable>>>
        + Send
        + Sync,
>;

/// Is the caller a member of the organization?
pub fn is_member_check(
    is_member: UserOrganizationLookup,
) -> BoxCheck<AppAuthz, OrganizationByIdView> {
    check_fn(
        move |caller: &CurrentUser, organization: &OrganizationByIdView| {
            is_member(caller.user_id, organization.organization_id)
        },
    )
}
