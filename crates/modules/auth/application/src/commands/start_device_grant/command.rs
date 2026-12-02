use cqrs::{Message, Write};
use kernel::ddd::PersistenceUnavailable;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// `ttl_seconds` is resolved by the endpoint from config.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartDeviceGrantCommand {
    pub ttl_seconds: i64,
}

/// The plaintext `device_code` is returned once (the CLI polls with it); only its hash is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartedDeviceGrant {
    pub device_code: String,
    pub user_code: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

impl Message for StartDeviceGrantCommand {
    type Side = Write;
    const TAG: &'static str = "StartDeviceGrantCommand";
    type Success = StartedDeviceGrant;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use time::OffsetDateTime;

    use super::{StartDeviceGrantCommand, StartedDeviceGrant};

    impl Sample for StartDeviceGrantCommand {
        fn samples() -> Vec<Self> {
            vec![Self { ttl_seconds: 600 }]
        }
    }

    impl Sample for StartedDeviceGrant {
        fn samples() -> Vec<Self> {
            vec![Self {
                device_code: "device-code".to_owned(),
                user_code: "ABCD-2345".to_owned(),
                expires_at: OffsetDateTime::UNIX_EPOCH,
            }]
        }
    }
}
