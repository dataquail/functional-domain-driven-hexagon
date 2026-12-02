//! `BillingContract.PrivateGroup`: the `billing` group, under `/orgs`.

use std::fmt;

use serde::de::{IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::datetime::DateTimeUtc;
use crate::decode::{Validate, path_params, serde_js};
use crate::error::contract_error;
use crate::ids::{OrganizationId, SubscriptionId};

contract_error!(SubscriptionNotFoundError = 404 { organization_id: OrganizationId, message: String });
contract_error!(SubscriptionAlreadyExistsError = 409 { organization_id: OrganizationId, message: String });

/// `status` is Stripe's subscription status, verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionResponse {
    pub id: SubscriptionId,
    pub organization_id: OrganizationId,
    pub status: String,
    #[serde(deserialize_with = "serde_js::nullable")]
    pub current_period_end: Option<DateTimeUtc>,
}

/// A struct with no fields: any JSON object or array decodes, `null` and scalars do not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StartSubscriptionPayload;

impl Serialize for StartSubscriptionPayload {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        serializer.serialize_map(Some(0))?.end()
    }
}

impl<'de> Deserialize<'de> for StartSubscriptionPayload {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct AnyObjectOrArray;

        impl<'de> Visitor<'de> for AnyObjectOrArray {
            type Value = StartSubscriptionPayload;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("object | array")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(StartSubscriptionPayload)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(StartSubscriptionPayload)
            }
        }

        deserializer.deserialize_any(AnyObjectOrArray)
    }
}

impl Validate for StartSubscriptionPayload {
    const ACCEPTS_ARRAY: bool = true;

    fn validate(self) -> Result<Self, String> {
        Ok(self)
    }
}

path_params!(OrgParams {
    org_id: OrganizationId = "orgId"
});

pub type StartSubscriptionSuccess = SubscriptionResponse;
pub type GetCurrentSubscriptionSuccess = SubscriptionResponse;
pub type CancelSubscriptionSuccess = SubscriptionResponse;
