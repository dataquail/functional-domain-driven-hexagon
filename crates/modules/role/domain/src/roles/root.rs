use kernel::ddd::UserId;

use super::role_value_object::RoleValueObject;

/// The platform roles granted to one user; every user has at most one. A list for stable
/// encoding, a set by the invariants of `grant` and `revoke`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolesRoot {
    pub user_id: UserId,
    pub roles: Vec<RoleValueObject>,
}
