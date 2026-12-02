use auth_application::commands::approve_device_grant::command::{
    ApproveDeviceGrantCommand, ApproveDeviceGrantError,
};
use axum::extract::State;
use contracts::auth_device::DeviceApprovalPayload;
use contracts::http_errors::{Gone, NotFound};
use cqrs::CommandBus;
use platform_infra::auth::Caller;
use platform_infra::http::{EmptyBody, HttpFailure, Payload, recover_persistence_unavailable};

fn to_http(error: ApproveDeviceGrantError) -> HttpFailure {
    match error {
        ApproveDeviceGrantError::DeviceGrantNotFound(_) => HttpFailure::declared(
            &NotFound::with_message("No pending device request for that code"),
        ),
        ApproveDeviceGrantError::DeviceGrantExpired(_) => {
            HttpFailure::declared(&Gone::with_message("That device code has expired"))
        }
        ApproveDeviceGrantError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// The signed-in user approves a CLI device grant with the code the CLI showed them.
pub async fn device_approve_endpoint(
    Caller(caller): Caller,
    State(command_bus): State<CommandBus>,
    Payload(payload): Payload<DeviceApprovalPayload>,
) -> Result<EmptyBody, HttpFailure> {
    command_bus
        .execute(ApproveDeviceGrantCommand {
            user_code: payload.user_code,
            user_id: caller.user_id,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
