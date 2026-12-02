use kernel::ddd::{OrganizationId, UserId};

use super::issued_role_value_object::IssuedRoleValueObject;

/// The roles one user holds within one organization. A list for stable encoding, a set on the
/// `role` axis by the invariants of `grant_role` and `revoke_role`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationRolesRoot {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
    pub roles: Vec<IssuedRoleValueObject>,
}
