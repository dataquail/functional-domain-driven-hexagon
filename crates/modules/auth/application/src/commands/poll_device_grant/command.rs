use auth_domain::device_grant::errors::{
    DeviceGrantExpired, DeviceGrantMissingError, DeviceGrantNotFound, DeviceGrantPending,
};
use cqrs::{Message, Write};
use kernel::ddd::PersistenceUnavailable;
use serde::{Deserialize, Serialize};

use crate::commands::mint_api_token::command::MintedApiToken;

/// The CLI's poll: exchange the device code for a token once the grant is approved. It mints on
/// the user's behalf, so it answers what the mint command does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PollDeviceGrantCommand {
    pub device_code: String,
    pub token_expires_in_days: i64,
}

impl Message for PollDeviceGrantCommand {
    type Side = Write;
    const TAG: &'static str = "PollDeviceGrantCommand";
    type Success = MintedApiToken;
    type Failure = PollDeviceGrantError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum PollDeviceGrantError {
    #[error(transparent)]
    DeviceGrantNotFound(DeviceGrantNotFound),
    #[error(transparent)]
    DeviceGrantExpired(DeviceGrantExpired),
    #[error(transparent)]
    DeviceGrantPending(DeviceGrantPending),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<DeviceGrantMissingError> for PollDeviceGrantError {
    fn from(error: DeviceGrantMissingError) -> Self {
        match error {
            DeviceGrantMissingError::DeviceGrantNotFound(missing) => {
                Self::DeviceGrantNotFound(missing)
            }
            DeviceGrantMissingError::PersistenceUnavailable(down) => {
                Self::PersistenceUnavailable(down)
            }
        }
    }
}

impl From<PersistenceUnavailable> for PollDeviceGrantError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use auth_domain::device_grant::errors::{
        DeviceGrantExpired, DeviceGrantNotFound, DeviceGrantPending,
    };
    use cqrs::testing::Sample;
    use kernel::ddd::PersistenceUnavailable;

    use super::{PollDeviceGrantCommand, PollDeviceGrantError};

    impl Sample for PollDeviceGrantCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                device_code: "device-code".to_owned(),
                token_expires_in_days: 90,
            }]
        }
    }

    impl Sample for PollDeviceGrantError {
        fn samples() -> Vec<Self> {
            vec![
                Self::DeviceGrantNotFound(DeviceGrantNotFound {}),
                Self::DeviceGrantExpired(DeviceGrantExpired {}),
                Self::DeviceGrantPending(DeviceGrantPending {}),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
