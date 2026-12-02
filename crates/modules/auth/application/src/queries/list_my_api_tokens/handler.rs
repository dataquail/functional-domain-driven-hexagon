use cqrs::HandlerResult;
use database::rows::ApiTokenRow;
use database::{Database, translate_database_errors};

use super::query::{ApiTokenSummaryView, ListMyApiTokensQuery};

/// The caller's active tokens, newest first.
#[tracing::instrument(name = "listMyApiTokensHandler", skip_all)]
pub async fn list_my_api_tokens_handler(
    database: &Database,
    query: ListMyApiTokensQuery,
) -> HandlerResult<ListMyApiTokensQuery> {
    let rows: Vec<ApiTokenRow> = database
        .rows(
            "SELECT * FROM auth.api_tokens WHERE user_id = $1 AND revoked_at IS NULL \
             ORDER BY created_at DESC",
            &[&query.user_id.into_uuid()],
        )
        .await
        .map_err(translate_database_errors)?;
    Ok(rows.into_iter().map(ApiTokenSummaryView::from).collect())
}
