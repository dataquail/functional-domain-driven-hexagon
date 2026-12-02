use kernel::ddd::{Event, OrganizationId};
use serde::{Deserialize, Serialize};

use super::id::SubscriptionId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "SubscriptionStarted", rename_all = "camelCase")]
pub struct SubscriptionStarted {
    pub subscription_id: SubscriptionId,
    pub organization_id: OrganizationId,
    pub stripe_subscription_id: String,
    pub status: String,
}

impl Event for SubscriptionStarted {
    const TAG: &'static str = "SubscriptionStarted";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "_tag",
    rename = "SubscriptionStatusChanged",
    rename_all = "camelCase"
)]
pub struct SubscriptionStatusChanged {
    pub subscription_id: SubscriptionId,
    pub organization_id: OrganizationId,
    pub status: String,
    pub previous_status: String,
}

impl Event for SubscriptionStatusChanged {
    const TAG: &'static str = "SubscriptionStatusChanged";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "_tag",
    rename = "SubscriptionCanceled",
    rename_all = "camelCase"
)]
pub struct SubscriptionCanceled {
    pub subscription_id: SubscriptionId,
    pub organization_id: OrganizationId,
}

impl Event for SubscriptionCanceled {
    const TAG: &'static str = "SubscriptionCanceled";
}
