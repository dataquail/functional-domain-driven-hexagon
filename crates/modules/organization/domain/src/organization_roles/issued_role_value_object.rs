use kernel::ddd::UserId;

use super::organization_role_value_object::OrganizationRoleValueObject;

/// One role assignment with its issuer, so the delete-then-insert save round-trips `issued_by`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedRoleValueObject {
    pub role: OrganizationRoleValueObject,
    pub issued_by: UserId,
}
