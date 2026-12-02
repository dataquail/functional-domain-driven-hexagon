use kernel::ddd::{Event, UserId};
use serde::{Deserialize, Serialize};

use super::value_objects::address_value_object::AddressValueObject;

/// `address` is `null` for a user provisioned without one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "UserCreated", rename_all = "camelCase")]
pub struct UserCreated {
    pub user_id: UserId,
    pub email: String,
    pub address: Option<AddressValueObject>,
}

impl Event for UserCreated {
    const TAG: &'static str = "UserCreated";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "UserDeleted", rename_all = "camelCase")]
pub struct UserDeleted {
    pub user_id: UserId,
}

impl Event for UserDeleted {
    const TAG: &'static str = "UserDeleted";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "UserAddressUpdated", rename_all = "camelCase")]
pub struct UserAddressUpdated {
    pub user_id: UserId,
    pub country: String,
    pub street: String,
    pub postal_code: String,
}

impl Event for UserAddressUpdated {
    const TAG: &'static str = "UserAddressUpdated";
}
