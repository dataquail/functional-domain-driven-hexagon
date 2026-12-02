use auth_domain::api_token::id::ApiTokenId;
use cqrs::{Message, Read};
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

/// The caller hashes the presented token first, so the secret never reaches the bus or a span.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindApiTokenByHashQuery {
    pub token_hash: String,
}

/// The token id stands in as a bearer caller's opaque principal id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiTokenPrincipalView {
    pub id: ApiTokenId,
    pub user_id: UserId,
}

impl Message for FindApiTokenByHashQuery {
    type Side = Read;
    const TAG: &'static str = "FindApiTokenByHashQuery";
    type Success = ApiTokenPrincipalView;
    type Failure = FindApiTokenByHashError;
}

/// Fieldless (a hash miss has no id to report); the middleware answers all three with a 401.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum FindApiTokenByHashError {
    #[error("ApiTokenNotFound")]
    ApiTokenNotFound,
    #[error("ApiTokenExpired")]
    ApiTokenExpired,
    #[error("ApiTokenRevoked")]
    ApiTokenRevoked,
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<PersistenceUnavailable> for FindApiTokenByHashError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use auth_domain::api_token::id::ApiTokenId;
    use cqrs::testing::Sample;
    use kernel::ddd::{PersistenceUnavailable, UserId};
    use uuid::Uuid;

    use super::{ApiTokenPrincipalView, FindApiTokenByHashError, FindApiTokenByHashQuery};

    impl Sample for FindApiTokenByHashQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                token_hash: "hash".to_owned(),
            }]
        }
    }

    impl Sample for ApiTokenPrincipalView {
        fn samples() -> Vec<Self> {
            vec![Self {
                id: ApiTokenId::new(Uuid::from_u128(1)),
                user_id: UserId::new(Uuid::from_u128(2)),
            }]
        }
    }

    impl Sample for FindApiTokenByHashError {
        fn samples() -> Vec<Self> {
            vec![
                Self::ApiTokenNotFound,
                Self::ApiTokenExpired,
                Self::ApiTokenRevoked,
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
