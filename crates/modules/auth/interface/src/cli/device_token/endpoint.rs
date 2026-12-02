use auth_application::commands::poll_device_grant::command::{
    PollDeviceGrantCommand, PollDeviceGrantError,
};
use axum::Extension;
use axum::extract::State;
use contracts::cli_auth::{
    DeviceAuthorizationPending, DeviceCodeNotFound, DeviceTokenExpired, DeviceTokenPayload,
    DeviceTokenResponse, TokenType,
};
use contracts::datetime::DateTimeUtc;
use cqrs::CommandBus;
use platform_infra::http::{ApiJson, HttpFailure, Payload, recover_persistence_unavailable};

use crate::http::endpoint_groups::AuthHttpDeps;

/// RFC 8628's shapes, which the CLI switches on: keep polling on pending, stop on the others.
fn to_http(error: PollDeviceGrantError) -> HttpFailure {
    match error {
        PollDeviceGrantError::DeviceGrantPending(_) => {
            HttpFailure::declared(&DeviceAuthorizationPending {
                message: "authorization_pending".to_owned(),
            })
        }
        PollDeviceGrantError::DeviceGrantExpired(_) => HttpFailure::declared(&DeviceTokenExpired {
            message: "expired_token".to_owned(),
        }),
        PollDeviceGrantError::DeviceGrantNotFound(_) => {
            HttpFailure::declared(&DeviceCodeNotFound {
                message: "invalid device code".to_owned(),
            })
        }
        PollDeviceGrantError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// Exchanges an approved device code for a bearer token, once.
pub async fn device_token_endpoint(
    Extension(deps): Extension<AuthHttpDeps>,
    State(command_bus): State<CommandBus>,
    Payload(payload): Payload<DeviceTokenPayload>,
) -> Result<ApiJson<DeviceTokenResponse>, HttpFailure> {
    let minted = command_bus
        .execute(PollDeviceGrantCommand {
            device_code: payload.device_code,
            token_expires_in_days: deps.api_token_default_ttl_days,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(ApiJson(DeviceTokenResponse {
        access_token: minted.token,
        token_type: TokenType::Bearer,
        expires_at: minted.api_token.expires_at.map(DateTimeUtc::new),
    }))
}
