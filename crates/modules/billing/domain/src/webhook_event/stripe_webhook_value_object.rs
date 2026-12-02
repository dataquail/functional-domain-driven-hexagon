use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// The handful of Stripe event types billing models; `type` keeps Stripe's literal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StripeWebhookEvent {
    Subscription(StripeSubscriptionWebhookEvent),
    Invoice(StripeInvoiceWebhookEvent),
    /// An event type not modeled yet: recorded and answered 200 so Stripe stops retrying.
    Unknown(StripeUnknownWebhookEvent),
}

impl StripeWebhookEvent {
    pub fn event_id(&self) -> &str {
        match self {
            Self::Subscription(event) => &event.event_id,
            Self::Invoice(event) => &event.event_id,
            Self::Unknown(event) => &event.event_id,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Subscription(event) => event.kind.as_str(),
            Self::Invoice(event) => event.kind.as_str(),
            Self::Unknown(event) => event.kind.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubscriptionEventType {
    #[serde(rename = "customer.subscription.created")]
    Created,
    #[serde(rename = "customer.subscription.updated")]
    Updated,
    #[serde(rename = "customer.subscription.deleted")]
    Deleted,
}

impl SubscriptionEventType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Created => "customer.subscription.created",
            Self::Updated => "customer.subscription.updated",
            Self::Deleted => "customer.subscription.deleted",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripeSubscriptionWebhookEvent {
    pub event_id: String,
    #[serde(rename = "type")]
    pub kind: SubscriptionEventType,
    pub subscription: StripeSubscriptionSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripeSubscriptionSnapshot {
    pub stripe_subscription_id: String,
    pub status: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub current_period_end: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InvoiceEventType {
    #[serde(rename = "invoice.paid")]
    Paid,
    #[serde(rename = "invoice.payment_failed")]
    PaymentFailed,
}

impl InvoiceEventType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Paid => "invoice.paid",
            Self::PaymentFailed => "invoice.payment_failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripeInvoiceWebhookEvent {
    pub event_id: String,
    #[serde(rename = "type")]
    pub kind: InvoiceEventType,
    pub invoice: StripeInvoiceReference,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripeInvoiceReference {
    pub stripe_subscription_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnknownEventType {
    #[serde(rename = "unknown")]
    Unknown,
}

impl UnknownEventType {
    pub const fn as_str(self) -> &'static str {
        "unknown"
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripeUnknownWebhookEvent {
    pub event_id: String,
    #[serde(rename = "type")]
    pub kind: UnknownEventType,
}
