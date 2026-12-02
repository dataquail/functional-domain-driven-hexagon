use auth_domain::api_token::id::ApiTokenId;
use auth_domain::api_token::root::ApiTokenRoot;
use cqrs::{Message, Write};
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// `expires_in_days` is resolved by the endpoint (payload or configured default), so the expiry
/// is computed against the server clock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MintApiTokenCommand {
    pub user_id: UserId,
    pub label: String,
    pub expires_in_days: i64,
}

/// The stored token, secret-free: only its hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiTokenView {
    pub id: ApiTokenId,
    pub user_id: UserId,
    pub token_hash: String,
    pub prefix: String,
    pub label: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub expires_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub revoked_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub last_used_at: OffsetDateTime,
}

impl From<ApiTokenRoot> for ApiTokenView {
    fn from(token: ApiTokenRoot) -> Self {
        Self {
            id: token.id,
            user_id: token.user_id,
            token_hash: token.token_hash,
            prefix: token.prefix,
            label: token.label,
            expires_at: token.expires_at,
            revoked_at: token.revoked_at,
            created_at: token.created_at,
            last_used_at: token.last_used_at,
        }
    }
}

/// The plaintext `token` is handed back exactly once; the dispatch runs in process, so it reaches
/// no wire but the endpoint's response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MintedApiToken {
    pub api_token: ApiTokenView,
    pub token: String,
}

impl Message for MintApiTokenCommand {
    type Side = Write;
    const TAG: &'static str = "MintApiTokenCommand";
    type Success = MintedApiToken;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use auth_domain::api_token::id::ApiTokenId;
    use cqrs::testing::Sample;
    use kernel::ddd::UserId;
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::{ApiTokenView, MintApiTokenCommand, MintedApiToken};

    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for MintApiTokenCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: USER,
                label: "ci".to_owned(),
                expires_in_days: 90,
            }]
        }
    }

    impl Sample for MintedApiToken {
        fn samples() -> Vec<Self> {
            let at = OffsetDateTime::UNIX_EPOCH;
            [None, Some(at)]
                .into_iter()
                .map(|expires_at| Self {
                    api_token: ApiTokenView {
                        id: ApiTokenId::new(Uuid::from_u128(2)),
                        user_id: USER,
                        token_hash: "hash".to_owned(),
                        prefix: "pat_abcd1234".to_owned(),
                        label: "ci".to_owned(),
                        expires_at,
                        revoked_at: None,
                        created_at: at,
                        last_used_at: at,
                    },
                    token: "pat_abcd1234_secret".to_owned(),
                })
                .collect()
        }
    }
}
