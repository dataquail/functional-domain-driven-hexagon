use auth_domain::api_token::id::ApiTokenId;
use cqrs::{Message, Read};
use database::rows::ApiTokenRow;
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListMyApiTokensQuery {
    pub user_id: UserId,
}

/// Secret-free: the display prefix and metadata, never the hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiTokenSummaryView {
    pub id: ApiTokenId,
    pub label: String,
    pub prefix: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub expires_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub last_used_at: OffsetDateTime,
}

impl From<ApiTokenRow> for ApiTokenSummaryView {
    fn from(row: ApiTokenRow) -> Self {
        Self {
            id: ApiTokenId::new(row.id),
            label: row.label,
            prefix: row.prefix,
            expires_at: row.expires_at,
            created_at: row.created_at,
            last_used_at: row.last_used_at,
        }
    }
}

impl Message for ListMyApiTokensQuery {
    type Side = Read;
    const TAG: &'static str = "ListMyApiTokensQuery";
    type Success = Vec<ApiTokenSummaryView>;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use auth_domain::api_token::id::ApiTokenId;
    use cqrs::testing::Sample;
    use kernel::ddd::UserId;
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::{ApiTokenSummaryView, ListMyApiTokensQuery};

    impl Sample for ListMyApiTokensQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: UserId::new(Uuid::from_u128(1)),
            }]
        }
    }

    impl Sample for ApiTokenSummaryView {
        fn samples() -> Vec<Self> {
            let at = OffsetDateTime::UNIX_EPOCH;
            [None, Some(at)]
                .into_iter()
                .map(|expires_at| Self {
                    id: ApiTokenId::new(Uuid::from_u128(2)),
                    label: "ci".to_owned(),
                    prefix: "pat_abcd1234".to_owned(),
                    expires_at,
                    created_at: at,
                    last_used_at: at,
                })
                .collect()
        }
    }
}
