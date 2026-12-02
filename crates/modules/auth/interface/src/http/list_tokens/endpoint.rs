use auth_application::queries::list_my_api_tokens::query::ListMyApiTokensQuery;
use axum::extract::State;
use contracts::auth_tokens::ApiTokenSummary;
use contracts::datetime::DateTimeUtc;
use contracts::ids::ApiTokenId;
use cqrs::QueryBus;
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, recover_persistence_unavailable};

/// The caller's active tokens, secret-free: the display prefix and metadata only.
pub async fn list_tokens_endpoint(
    Caller(caller): Caller,
    State(query_bus): State<QueryBus>,
) -> Result<ApiJson<Vec<ApiTokenSummary>>, HttpFailure> {
    let tokens = query_bus
        .execute(ListMyApiTokensQuery {
            user_id: caller.user_id,
        })
        .await
        .map_err(|failure| {
            HttpFailure::from_failure(failure, |down| {
                HttpFailure::declared(&recover_persistence_unavailable(down))
            })
        })?;
    Ok(ApiJson(
        tokens
            .into_iter()
            .map(|token| ApiTokenSummary {
                id: ApiTokenId::new(token.id.into_uuid()),
                label: token.label,
                prefix: token.prefix,
                expires_at: token.expires_at.map(DateTimeUtc::new),
                created_at: DateTimeUtc::new(token.created_at),
                last_used_at: DateTimeUtc::new(token.last_used_at),
            })
            .collect(),
    ))
}
