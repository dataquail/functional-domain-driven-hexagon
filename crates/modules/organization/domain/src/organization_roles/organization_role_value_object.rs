use std::fmt;

use serde::{Deserialize, Serialize};

/// The closed set of elevated roles a member can hold within one organization; plain membership
/// is the floor beneath them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OrganizationRoleValueObject {
    #[serde(rename = "admin")]
    Admin,
}

impl OrganizationRoleValueObject {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "admin" => Some(Self::Admin),
            _ => None,
        }
    }
}

impl fmt::Display for OrganizationRoleValueObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
