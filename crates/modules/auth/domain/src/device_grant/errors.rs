use kernel::ddd::PersistenceUnavailable;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("DeviceGrantNotFound")]
pub struct DeviceGrantNotFound {}

impl DeviceGrantNotFound {
    pub const TAG: &'static str = "DeviceGrantNotFound";
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("DeviceGrantExpired")]
pub struct DeviceGrantExpired {}

impl DeviceGrantExpired {
    pub const TAG: &'static str = "DeviceGrantExpired";
}

/// The grant has not been approved yet: the CLI keeps polling.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("DeviceGrantPending")]
pub struct DeviceGrantPending {}

impl DeviceGrantPending {
    pub const TAG: &'static str = "DeviceGrantPending";
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("UserCodeEntropyExhausted")]
pub struct UserCodeEntropyExhausted {}

/// What `update_one` and `delete_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DeviceGrantMissingError {
    #[error(transparent)]
    DeviceGrantNotFound(DeviceGrantNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<DeviceGrantNotFound> for DeviceGrantMissingError {
    fn from(error: DeviceGrantNotFound) -> Self {
        Self::DeviceGrantNotFound(error)
    }
}

impl From<PersistenceUnavailable> for DeviceGrantMissingError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}
