use kernel::ddd::{Field, Spec, Specification};

use super::webhook_event_record_value_object::WebhookEventRecord;

pub const STRIPE_EVENT_ID: Field<WebhookEventRecord, String> =
    Field::new("stripeEventId", |record| &record.stripe_event_id);

pub fn with_stripe_event_id(
    stripe_event_id: impl Into<String>,
) -> Specification<WebhookEventRecord> {
    Spec::eq(STRIPE_EVENT_ID, stripe_event_id.into())
}
