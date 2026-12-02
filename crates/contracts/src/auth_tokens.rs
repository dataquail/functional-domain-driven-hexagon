//! `AuthContract.TokensGroup`: the `authTokens` group, under `/auth/tokens`.

use serde::{Deserialize, Serialize};

use crate::datetime::DateTimeUtc;
use crate::decode::{Validate, check, path_params, serde_js};
use crate::ids::ApiTokenId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiTokenSummary {
    pub id: ApiTokenId,
    pub label: String,
    pub prefix: String,
    #[serde(deserialize_with = "serde_js::nullable")]
    pub expires_at: Option<DateTimeUtc>,
    pub created_at: DateTimeUtc,
    pub last_used_at: DateTimeUtc,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateApiTokenPayload {
    pub label: String,
    #[serde(
        default,
        deserialize_with = "serde_js::optional_int",
        skip_serializing_if = "Option::is_none"
    )]
    pub expires_in_days: Option<i64>,
}

impl Validate for CreateApiTokenPayload {
    fn validate(self) -> Result<Self, String> {
        check::length_between("label", &self.label, 1, 255)?;
        if let Some(days) = self.expires_in_days {
            check::between("expiresInDays", days, 1, 3650)?;
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateApiTokenResponse {
    pub id: ApiTokenId,
    pub token: String,
    pub prefix: String,
    #[serde(deserialize_with = "serde_js::nullable")]
    pub expires_at: Option<DateTimeUtc>,
}

path_params!(ApiTokenIdParams {
    id: ApiTokenId = "id"
});

pub type CreateSuccess = CreateApiTokenResponse;
pub type ListSuccess = Vec<ApiTokenSummary>;
