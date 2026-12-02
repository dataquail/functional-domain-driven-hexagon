use std::fmt;
use std::str::FromStr;

use kernel::ddd::{Scalar, ScalarValue};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DeviceGrantId(Uuid);

impl DeviceGrantId {
    pub const fn new(id: Uuid) -> Self {
        Self(id)
    }

    pub const fn into_uuid(self) -> Uuid {
        self.0
    }
}

impl FromStr for DeviceGrantId {
    type Err = uuid::Error;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(raw).map(Self)
    }
}

impl fmt::Display for DeviceGrantId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0.hyphenated(), f)
    }
}

impl ScalarValue for DeviceGrantId {
    fn to_scalar(&self) -> Scalar {
        Scalar::Uuid(self.0)
    }
}
