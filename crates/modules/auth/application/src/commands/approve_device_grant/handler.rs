use auth_domain::device_grant::errors::{DeviceGrantExpired, DeviceGrantNotFound};
use auth_domain::device_grant::root_ops::approve;
use auth_domain::device_grant::specification::{is_expired, with_user_code};
use auth_domain::ports::repositories::device_grant_repository::DeviceGrantRepository;
use cqrs::HandlerResult;
use kernel::ports::Clock;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{ApproveDeviceGrantCommand, ApproveDeviceGrantError};

/// Idempotent: re-approving re-stamps the grant, so a double submit is harmless.
#[tracing::instrument(name = "approveDeviceGrantHandler", skip_all)]
pub async fn approve_device_grant_handler(
    grants: &dyn DeviceGrantRepository,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    command: ApproveDeviceGrantCommand,
) -> HandlerResult<ApproveDeviceGrantCommand> {
    async move {
        let Some(grant) = grants
            .find_one(&with_user_code(command.user_code))
            .await
            .map_err(|failure| failure.map_expected(ApproveDeviceGrantError::from))?
        else {
            return Err(
                ApproveDeviceGrantError::DeviceGrantNotFound(DeviceGrantNotFound {}).into(),
            );
        };
        let now = clock.now();
        if is_expired(&grant, now) {
            return Err(ApproveDeviceGrantError::DeviceGrantExpired(DeviceGrantExpired {}).into());
        }
        grants
            .update_one(&approve(&grant, command.user_id, now))
            .await
            .map_err(|failure| failure.map_expected(ApproveDeviceGrantError::from))
    }
    .with_unit_of_work(unit_of_work)
    .await
}
