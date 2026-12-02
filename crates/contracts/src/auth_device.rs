//! `AuthContract.DeviceApprovalGroup`: the `authDevice` group, under `/auth/device`.

use serde::{Deserialize, Serialize};

use crate::decode::{Validate, check};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceApprovalPayload {
    pub user_code: String,
}

impl Validate for DeviceApprovalPayload {
    fn validate(self) -> Result<Self, String> {
        check::length_between("userCode", &self.user_code, 1, 32)?;
        Ok(self)
    }
}
