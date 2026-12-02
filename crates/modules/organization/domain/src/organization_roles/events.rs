use kernel::ddd::{Event, OrganizationId, UserId};
use serde::{Deserialize, Serialize};

use super::organization_role_value_object::OrganizationRoleValueObject;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "_tag",
    rename = "OrganizationRoleGranted",
    rename_all = "camelCase"
)]
pub struct OrganizationRoleGranted {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
    pub role: OrganizationRoleValueObject,
    pub issued_by: UserId,
}

impl Event for OrganizationRoleGranted {
    const TAG: &'static str = "OrganizationRoleGranted";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "_tag",
    rename = "OrganizationRoleRevoked",
    rename_all = "camelCase"
)]
pub struct OrganizationRoleRevoked {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
    pub role: OrganizationRoleValueObject,
}

impl Event for OrganizationRoleRevoked {
    const TAG: &'static str = "OrganizationRoleRevoked";
}
