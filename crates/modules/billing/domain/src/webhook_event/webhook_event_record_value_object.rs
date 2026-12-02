use time::OffsetDateTime;

/// One line of the write-once idempotency log of Stripe deliveries, keyed by Stripe's event id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookEventRecord {
    pub stripe_event_id: String,
    pub received_at: OffsetDateTime,
}
