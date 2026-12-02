use kernel::ddd::PersistenceUnavailable;
use serde::{Deserialize, Serialize};

/// Absent, or not the caller's: a foreign token is reported as missing, never revealed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("ApiTokenNotFound")]
pub struct ApiTokenNotFound {}

impl ApiTokenNotFound {
    pub const TAG: &'static str = "ApiTokenNotFound";
}

/// What `update_one` and `delete_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ApiTokenMissingError {
    #[error(transparent)]
    ApiTokenNotFound(ApiTokenNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<ApiTokenNotFound> for ApiTokenMissingError {
    fn from(error: ApiTokenNotFound) -> Self {
        Self::ApiTokenNotFound(error)
    }
}

impl From<PersistenceUnavailable> for ApiTokenMissingError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}
