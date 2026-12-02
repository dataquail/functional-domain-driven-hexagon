//! `AuthContract.PublicGroup`: the `auth` group (login, callback, logout), under `/auth`.

use serde::{Deserialize, Serialize};

use crate::decode::Validate;

/// The OIDC callback's query. Every key optional; extra keys ignored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallbackParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_description: Option<String>,
}

impl Validate for CallbackParams {
    fn validate(self) -> Result<Self, String> {
        Ok(self)
    }
}
