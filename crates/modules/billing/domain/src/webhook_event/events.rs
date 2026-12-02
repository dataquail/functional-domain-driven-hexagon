use kernel::ddd::Event;
use serde::{Deserialize, Serialize};

pub use super::stripe_webhook_value_object::{
    InvoiceEventType, StripeInvoiceReference, StripeInvoiceWebhookEvent,
    StripeSubscriptionSnapshot, StripeSubscriptionWebhookEvent, StripeUnknownWebhookEvent,
    StripeWebhookEvent, SubscriptionEventType, UnknownEventType,
};

/// A fresh delivery, verified and claimed; it carries the parsed event so a subscriber fans out
/// by type without re-reading the wire payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "_tag",
    rename = "StripeWebhookIngested",
    rename_all = "camelCase"
)]
pub struct StripeWebhookIngested {
    pub stripe_event: StripeWebhookEvent,
}

impl Event for StripeWebhookIngested {
    const TAG: &'static str = "StripeWebhookIngested";
}
