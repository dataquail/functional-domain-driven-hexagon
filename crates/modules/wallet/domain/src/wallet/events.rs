use kernel::ddd::{Event, OrganizationId};
use serde::{Deserialize, Serialize};

use super::id::WalletId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "WalletCreated", rename_all = "camelCase")]
pub struct WalletCreated {
    pub wallet_id: WalletId,
    pub organization_id: OrganizationId,
}

impl Event for WalletCreated {
    const TAG: &'static str = "WalletCreated";
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "WalletCredited", rename_all = "camelCase")]
pub struct WalletCredited {
    pub wallet_id: WalletId,
    #[serde(with = "js_number")]
    pub amount: f64,
    #[serde(with = "js_number")]
    pub new_balance: f64,
}

impl Event for WalletCredited {
    const TAG: &'static str = "WalletCredited";
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "WalletDebited", rename_all = "camelCase")]
pub struct WalletDebited {
    pub wallet_id: WalletId,
    #[serde(with = "js_number")]
    pub amount: f64,
    #[serde(with = "js_number")]
    pub new_balance: f64,
}

impl Event for WalletDebited {
    const TAG: &'static str = "WalletDebited";
}

/// Encodes a number the way `JSON.stringify` does: a whole value without a fractional part.
pub(crate) mod js_number {
    use serde::{Deserialize, Deserializer, Serializer};

    /// 2^53: past it an `f64` no longer holds every integer, and JavaScript would not either.
    const MAX_SAFE: f64 = 9_007_199_254_740_992.0;

    pub fn serialize<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
        if value.fract() == 0.0 && value.abs() <= MAX_SAFE {
            serializer.serialize_i64(*value as i64)
        } else {
            serializer.serialize_f64(*value)
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
        f64::deserialize(deserializer)
    }
}
