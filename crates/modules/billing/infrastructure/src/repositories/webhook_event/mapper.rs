use billing_domain::webhook_event::webhook_event_record_value_object::WebhookEventRecord;
use database::rows::WebhookEventRow;
use platform_infra::database::ColumnMap;

pub const COLUMNS: &ColumnMap = &[("stripeEventId", "stripe_event_id")];

pub fn to_domain(row: WebhookEventRow) -> WebhookEventRecord {
    WebhookEventRecord {
        stripe_event_id: row.stripe_event_id,
        received_at: row.received_at,
    }
}
