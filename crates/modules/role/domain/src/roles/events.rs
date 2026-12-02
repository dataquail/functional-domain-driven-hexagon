use kernel::ddd::{Event, UserId};
use serde::{Deserialize, Serialize};

use super::role_value_object::RoleValueObject;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "RoleGranted", rename_all = "camelCase")]
pub struct RoleGranted {
    pub user_id: UserId,
    pub role: RoleValueObject,
}

impl Event for RoleGranted {
    const TAG: &'static str = "RoleGranted";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "RoleRevoked", rename_all = "camelCase")]
pub struct RoleRevoked {
    pub user_id: UserId,
    pub role: RoleValueObject,
}

impl Event for RoleRevoked {
    const TAG: &'static str = "RoleRevoked";
}
