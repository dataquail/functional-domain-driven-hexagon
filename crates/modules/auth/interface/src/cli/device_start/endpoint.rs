use auth_application::commands::start_device_grant::command::StartDeviceGrantCommand;
use axum::Extension;
use axum::extract::State;
use contracts::cli_auth::DeviceStartResponse;
use cqrs::CommandBus;
use platform_infra::http::{ApiJson, HttpFailure, recover_persistence_unavailable};

use crate::http::endpoint_groups::AuthHttpDeps;
use crate::http::set_cookie_util::encode_uri_component;

/// Starts a device grant: the codes, and the URL the user opens to approve it.
pub async fn device_start_endpoint(
    Extension(deps): Extension<AuthHttpDeps>,
    State(command_bus): State<CommandBus>,
) -> Result<ApiJson<DeviceStartResponse>, HttpFailure> {
    let started = command_bus
        .execute(StartDeviceGrantCommand {
            ttl_seconds: deps.device_code_ttl_seconds,
        })
        .await
        .map_err(|failure| {
            HttpFailure::from_failure(failure, |down| {
                HttpFailure::declared(&recover_persistence_unavailable(down))
            })
        })?;
    let verification_uri = format!("{}/device", deps.app_url);
    Ok(ApiJson(DeviceStartResponse {
        verification_uri_complete: format!(
            "{verification_uri}?code={}",
            encode_uri_component(&started.user_code)
        ),
        verification_uri,
        device_code: started.device_code,
        user_code: started.user_code,
        interval: deps.device_poll_interval_seconds,
        expires_in: deps.device_code_ttl_seconds,
    }))
}
