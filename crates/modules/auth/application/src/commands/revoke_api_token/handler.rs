use auth_domain::api_token::errors::ApiTokenNotFound;
use auth_domain::api_token::specification::with_id;
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use cqrs::HandlerResult;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{RevokeApiTokenCommand, RevokeApiTokenError};

/// A token that is not the caller's is refused as not found, so another user's tokens are never
/// revealed.
#[tracing::instrument(name = "revokeApiTokenHandler", skip_all)]
pub async fn revoke_api_token_handler(
    tokens: &dyn ApiTokenRepository,
    unit_of_work: &UnitOfWork,
    command: RevokeApiTokenCommand,
) -> HandlerResult<RevokeApiTokenCommand> {
    async move {
        let token = tokens
            .find_one(&with_id(command.api_token_id))
            .await
            .map_err(|failure| failure.map_expected(RevokeApiTokenError::from))?;
        if !token.is_some_and(|owned| owned.user_id == command.user_id) {
            return Err(RevokeApiTokenError::ApiTokenNotFound(ApiTokenNotFound {}).into());
        }
        tokens
            .delete_one(command.api_token_id)
            .await
            .map_err(|failure| failure.map_expected(RevokeApiTokenError::from))
    }
    .with_unit_of_work(unit_of_work)
    .await
}
