use std::fmt;

use serde::{Deserialize, Serialize};

/// The closed set of platform-wide roles. A string outside it is refused at every boundary that
/// decodes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoleValueObject {
    #[serde(rename = "super_admin")]
    SuperAdmin,
}

impl RoleValueObject {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SuperAdmin => "super_admin",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "super_admin" => Some(Self::SuperAdmin),
            _ => None,
        }
    }
}

impl fmt::Display for RoleValueObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
