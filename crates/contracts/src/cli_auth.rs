//! `CliAuthContract.ts`: the `cliAuth` group (RFC 8628 device grant), under `/cli/device`.

use serde::{Deserialize, Serialize};

use crate::datetime::DateTimeUtc;
use crate::decode::{Validate, serde_js};
use crate::error::contract_error;

contract_error!(DeviceAuthorizationPending = 400 { message: String });
contract_error!(DeviceTokenExpired = 400 { message: String });
contract_error!(DeviceCodeNotFound = 400 { message: String });

/// Field names are RFC 8628's `snake_case`, as the contract spells them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceStartResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub verification_uri_complete: String,
    #[serde(deserialize_with = "serde_js::int")]
    pub interval: i64,
    #[serde(deserialize_with = "serde_js::int")]
    pub expires_in: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceTokenPayload {
    pub device_code: String,
}

impl Validate for DeviceTokenPayload {
    fn validate(self) -> Result<Self, String> {
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TokenType {
    Bearer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceTokenResponse {
    pub access_token: String,
    pub token_type: TokenType,
    #[serde(deserialize_with = "serde_js::nullable")]
    pub expires_at: Option<DateTimeUtc>,
}

pub type DeviceStartSuccess = DeviceStartResponse;
pub type DeviceTokenSuccess = DeviceTokenResponse;
