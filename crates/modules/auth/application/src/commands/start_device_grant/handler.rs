use auth_domain::device_grant::id::DeviceGrantId;
use auth_domain::device_grant::root_ops::{StartInput, start, to_user_code};
use auth_domain::domain_services::credential_hash::domain_service::credential_hash;
use auth_domain::ports::repositories::device_grant_repository::DeviceGrantRepository;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use cqrs::{Defect, Failure, HandlerResult};
use kernel::ports::{Clock, Crypto};
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{StartDeviceGrantCommand, StartedDeviceGrant};

const DEVICE_CODE_BYTES: usize = 32;
const USER_CODE_BYTES: usize = 16;

/// A user-code collision inside the short TTL is astronomically unlikely; one that hit the unique
/// index would surface as a defect, and the CLI retries.
#[tracing::instrument(name = "startDeviceGrantHandler", skip_all)]
pub async fn start_device_grant_handler(
    grants: &dyn DeviceGrantRepository,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    crypto: &dyn Crypto,
    command: StartDeviceGrantCommand,
) -> HandlerResult<StartDeviceGrantCommand> {
    async move {
        let device_code = URL_SAFE_NO_PAD.encode(crypto.random_bytes(DEVICE_CODE_BYTES));
        let user_code = to_user_code(&crypto.random_bytes(USER_CODE_BYTES))
            .map_err(|exhausted| Failure::Defect(Defect::new(exhausted)))?;
        let grant = start(StartInput {
            id: DeviceGrantId::new(crypto.random_uuid_v4()),
            device_code_hash: credential_hash(&device_code),
            user_code: user_code.clone(),
            now: clock.now(),
            ttl_seconds: command.ttl_seconds,
        });
        grants.insert_one(&grant).await?;
        Ok(StartedDeviceGrant {
            device_code,
            user_code,
            expires_at: grant.expires_at,
        })
    }
    .with_unit_of_work(unit_of_work)
    .await
}
