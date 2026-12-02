use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct SubscriptionRow {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub stripe_customer_id: String,
    pub stripe_subscription_id: String,
    pub status: String,
    pub current_period_end: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

crate::impl_from_row!(SubscriptionRow {
    id,
    organization_id,
    stripe_customer_id,
    stripe_subscription_id,
    status,
    current_period_end,
    created_at,
    updated_at,
});

#[derive(Clone, Debug, PartialEq)]
pub struct WebhookEventRow {
    pub stripe_event_id: String,
    pub received_at: OffsetDateTime,
}

crate::impl_from_row!(WebhookEventRow {
    stripe_event_id,
    received_at
});
