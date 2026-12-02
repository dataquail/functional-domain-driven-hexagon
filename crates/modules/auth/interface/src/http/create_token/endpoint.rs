use auth_application::commands::mint_api_token::command::MintApiTokenCommand;
use axum::Extension;
use axum::extract::State;
use contracts::auth_tokens::{CreateApiTokenPayload, CreateApiTokenResponse};
use contracts::datetime::DateTimeUtc;
use contracts::ids::ApiTokenId;
use cqrs::CommandBus;
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, Payload, recover_persistence_unavailable};

use crate::http::endpoint_groups::AuthHttpDeps;

/// Mints a token for the caller and returns its plaintext exactly once; only its hash is stored.
pub async fn create_token_endpoint(
    Caller(caller): Caller,
    Extension(deps): Extension<AuthHttpDeps>,
    State(command_bus): State<CommandBus>,
    Payload(payload): Payload<CreateApiTokenPayload>,
) -> Result<ApiJson<CreateApiTokenResponse>, HttpFailure> {
    let minted = command_bus
        .execute(MintApiTokenCommand {
            user_id: caller.user_id,
            label: payload.label,
            expires_in_days: payload
                .expires_in_days
                .unwrap_or(deps.api_token_default_ttl_days),
        })
        .await
        .map_err(|failure| {
            HttpFailure::from_failure(failure, |down| {
                HttpFailure::declared(&recover_persistence_unavailable(down))
            })
        })?;
    Ok(ApiJson(CreateApiTokenResponse {
        id: ApiTokenId::new(minted.api_token.id.into_uuid()),
        token: minted.token,
        prefix: minted.api_token.prefix,
        expires_at: minted.api_token.expires_at.map(DateTimeUtc::new),
    }))
}
