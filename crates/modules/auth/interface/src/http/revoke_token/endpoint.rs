use auth_application::commands::revoke_api_token::command::{
    RevokeApiTokenCommand, RevokeApiTokenError,
};
use auth_domain::api_token::id::ApiTokenId;
use axum::extract::State;
use contracts::auth_tokens::ApiTokenIdParams;
use contracts::http_errors::NotFound;
use cqrs::CommandBus;
use platform_infra::auth::Caller;
use platform_infra::http::{EmptyBody, HttpFailure, Path, recover_persistence_unavailable};

fn to_http(error: RevokeApiTokenError) -> HttpFailure {
    match error {
        RevokeApiTokenError::ApiTokenNotFound(_) => {
            HttpFailure::declared(&NotFound::with_message("API token not found"))
        }
        RevokeApiTokenError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// The command scopes the revoke to the owner, so another caller's token is a 404 that does not
/// reveal it exists.
pub async fn revoke_token_endpoint(
    Caller(caller): Caller,
    Path(params): Path<ApiTokenIdParams>,
    State(command_bus): State<CommandBus>,
) -> Result<EmptyBody, HttpFailure> {
    command_bus
        .execute(RevokeApiTokenCommand {
            api_token_id: ApiTokenId::new(params.id.into_uuid()),
            user_id: caller.user_id,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
