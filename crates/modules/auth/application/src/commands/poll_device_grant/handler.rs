use auth_domain::device_grant::errors::{
    DeviceGrantExpired, DeviceGrantMissingError, DeviceGrantNotFound, DeviceGrantPending,
};
use auth_domain::device_grant::root::DeviceGrantStatus;
use auth_domain::device_grant::specification::{is_expired, with_code_hash};
use auth_domain::domain_services::credential_hash::domain_service::credential_hash;
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use auth_domain::ports::repositories::device_grant_repository::DeviceGrantRepository;
use cqrs::{Failure, HandlerResult};
use kernel::ports::{Clock, Crypto};
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{PollDeviceGrantCommand, PollDeviceGrantError};
use crate::commands::mint_api_token::handler::{MintInputs, mint_api_token_core};

const CLI_TOKEN_LABEL: &str = "cli";

pub struct PollDeviceGrantDependencies<'a> {
    pub grants: &'a dyn DeviceGrantRepository,
    pub tokens: &'a dyn ApiTokenRepository,
    pub unit_of_work: &'a UnitOfWork,
    pub clock: &'a dyn Clock,
    pub crypto: &'a dyn Crypto,
}

/// Single use: a lapsed grant is consumed and refused, a pending one keeps the CLI polling, and
/// an approved one is exchanged for a token and consumed in the same transaction, so one grant
/// never mints twice.
#[tracing::instrument(name = "pollDeviceGrantHandler", skip_all, fields(user.id))]
pub async fn poll_device_grant_handler(
    deps: PollDeviceGrantDependencies<'_>,
    command: PollDeviceGrantCommand,
) -> HandlerResult<PollDeviceGrantCommand> {
    async {
        let Some(grant) = deps
            .grants
            .find_one(&with_code_hash(credential_hash(&command.device_code)))
            .await
            .map_err(|failure| failure.map_expected(PollDeviceGrantError::from))?
        else {
            return Err(PollDeviceGrantError::DeviceGrantNotFound(DeviceGrantNotFound {}).into());
        };
        if is_expired(&grant, deps.clock.now()) {
            match deps.grants.delete_one(grant.id).await {
                Ok(())
                | Err(Failure::Expected(DeviceGrantMissingError::DeviceGrantNotFound(_))) => {}
                Err(failure) => return Err(failure.map_expected(PollDeviceGrantError::from)),
            }
            return Err(PollDeviceGrantError::DeviceGrantExpired(DeviceGrantExpired {}).into());
        }
        let user_id = match (grant.status, grant.user_id) {
            (DeviceGrantStatus::Approved, Some(user_id)) => user_id,
            _ => {
                return Err(PollDeviceGrantError::DeviceGrantPending(DeviceGrantPending {}).into());
            }
        };
        let minted = mint_api_token_core(
            deps.tokens,
            deps.clock,
            deps.crypto,
            MintInputs {
                user_id,
                label: CLI_TOKEN_LABEL.to_owned(),
                expires_in_days: command.token_expires_in_days,
            },
        )
        .await
        .map_err(|failure| failure.map_expected(PollDeviceGrantError::from))?;
        deps.grants
            .delete_one(grant.id)
            .await
            .map_err(|failure| failure.map_expected(PollDeviceGrantError::from))?;
        Ok(minted)
    }
    .with_unit_of_work(deps.unit_of_work)
    .await
}
