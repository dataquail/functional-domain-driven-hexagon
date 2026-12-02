use auth_domain::api_token::errors::{ApiTokenMissingError, ApiTokenNotFound};
use auth_domain::api_token::id::ApiTokenId;
use cqrs::{Message, Write};
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

/// Carries the caller, so a token that is someone else's is reported as `ApiTokenNotFound`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokeApiTokenCommand {
    pub api_token_id: ApiTokenId,
    pub user_id: UserId,
}

impl Message for RevokeApiTokenCommand {
    type Side = Write;
    const TAG: &'static str = "RevokeApiTokenCommand";
    type Success = ();
    type Failure = RevokeApiTokenError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum RevokeApiTokenError {
    #[error(transparent)]
    ApiTokenNotFound(ApiTokenNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<ApiTokenMissingError> for RevokeApiTokenError {
    fn from(error: ApiTokenMissingError) -> Self {
        match error {
            ApiTokenMissingError::ApiTokenNotFound(missing) => Self::ApiTokenNotFound(missing),
            ApiTokenMissingError::PersistenceUnavailable(down) => {
                Self::PersistenceUnavailable(down)
            }
        }
    }
}

impl From<PersistenceUnavailable> for RevokeApiTokenError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use auth_domain::api_token::errors::ApiTokenNotFound;
    use auth_domain::api_token::id::ApiTokenId;
    use cqrs::testing::Sample;
    use kernel::ddd::{PersistenceUnavailable, UserId};
    use uuid::Uuid;

    use super::{RevokeApiTokenCommand, RevokeApiTokenError};

    impl Sample for RevokeApiTokenCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                api_token_id: ApiTokenId::new(Uuid::from_u128(1)),
                user_id: UserId::new(Uuid::from_u128(2)),
            }]
        }
    }

    impl Sample for RevokeApiTokenError {
        fn samples() -> Vec<Self> {
            vec![
                Self::ApiTokenNotFound(ApiTokenNotFound {}),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
