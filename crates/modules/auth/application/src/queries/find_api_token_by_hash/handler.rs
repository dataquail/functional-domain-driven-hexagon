use auth_domain::api_token::id::ApiTokenId;
use cqrs::HandlerResult;
use database::rows::ApiTokenRow;
use database::{Database, translate_database_errors};
use kernel::ddd::UserId;
use kernel::ports::Clock;

use super::query::{ApiTokenPrincipalView, FindApiTokenByHashError, FindApiTokenByHashQuery};

/// An absent `expires_at` never lapses on time.
#[tracing::instrument(name = "findApiTokenByHashHandler", skip_all)]
pub async fn find_api_token_by_hash_handler(
    database: &Database,
    clock: &dyn Clock,
    query: FindApiTokenByHashQuery,
) -> HandlerResult<FindApiTokenByHashQuery> {
    let row: Option<ApiTokenRow> = database
        .maybe_row(
            "SELECT * FROM auth.api_tokens WHERE token_hash = $1",
            &[&query.token_hash],
        )
        .await
        .map_err(translate_database_errors)?;
    let Some(row) = row else {
        return Err(FindApiTokenByHashError::ApiTokenNotFound.into());
    };
    if row.revoked_at.is_some() {
        return Err(FindApiTokenByHashError::ApiTokenRevoked.into());
    }
    if row
        .expires_at
        .is_some_and(|expires_at| expires_at <= clock.now())
    {
        return Err(FindApiTokenByHashError::ApiTokenExpired.into());
    }
    Ok(ApiTokenPrincipalView {
        id: ApiTokenId::new(row.id),
        user_id: UserId::new(row.user_id),
    })
}
