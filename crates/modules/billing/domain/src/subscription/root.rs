use kernel::ddd::OrganizationId;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use super::id::SubscriptionId;

/// `status` is Stripe's free-form string: Stripe owns the lifecycle and ships new statuses
/// without notice, and no domain decision reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionRoot {
    pub id: SubscriptionId,
    pub organization_id: OrganizationId,
    pub stripe_customer_id: String,
    pub stripe_subscription_id: String,
    pub status: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub current_period_end: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}
