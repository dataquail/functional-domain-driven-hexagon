use auth_domain::device_grant::errors::{
    DeviceGrantExpired, DeviceGrantMissingError, DeviceGrantNotFound,
};
use cqrs::{Message, Write};
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

/// The signed-in user submits the code the CLI showed them; the grant is bound to them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApproveDeviceGrantCommand {
    pub user_code: String,
    pub user_id: UserId,
}

impl Message for ApproveDeviceGrantCommand {
    type Side = Write;
    const TAG: &'static str = "ApproveDeviceGrantCommand";
    type Success = ();
    type Failure = ApproveDeviceGrantError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum ApproveDeviceGrantError {
    #[error(transparent)]
    DeviceGrantNotFound(DeviceGrantNotFound),
    #[error(transparent)]
    DeviceGrantExpired(DeviceGrantExpired),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<DeviceGrantMissingError> for ApproveDeviceGrantError {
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

impl From<PersistenceUnavailable> for ApproveDeviceGrantError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use auth_domain::device_grant::errors::{DeviceGrantExpired, DeviceGrantNotFound};
    use cqrs::testing::Sample;
    use kernel::ddd::{PersistenceUnavailable, UserId};
    use uuid::Uuid;

    use super::{ApproveDeviceGrantCommand, ApproveDeviceGrantError};

    impl Sample for ApproveDeviceGrantCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_code: "ABCD-2345".to_owned(),
                user_id: UserId::new(Uuid::from_u128(1)),
            }]
        }
    }

    impl Sample for ApproveDeviceGrantError {
        fn samples() -> Vec<Self> {
            vec![
                Self::DeviceGrantNotFound(DeviceGrantNotFound {}),
                Self::DeviceGrantExpired(DeviceGrantExpired {}),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
