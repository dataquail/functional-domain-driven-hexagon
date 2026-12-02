use pretty_assertions::assert_eq;
use time::macros::datetime;

use super::events::{
    InvoiceEventType, StripeInvoiceReference, StripeInvoiceWebhookEvent,
    StripeSubscriptionSnapshot, StripeSubscriptionWebhookEvent, StripeUnknownWebhookEvent,
    StripeWebhookEvent, StripeWebhookIngested, SubscriptionEventType, UnknownEventType,
};

fn round_trips(event: &StripeWebhookIngested, expected: serde_json::Value) {
    let encoded = serde_json::to_value(event).unwrap();
    assert_eq!(encoded, expected);
    assert_eq!(
        &serde_json::from_value::<StripeWebhookIngested>(encoded).unwrap(),
        event
    );
}

#[test]
fn stripe_webhook_ingested_travels_in_the_ts_payload_shape_for_every_variant() {
    round_trips(
        &StripeWebhookIngested {
            stripe_event: StripeWebhookEvent::Subscription(StripeSubscriptionWebhookEvent {
                event_id: "evt_1".to_owned(),
                kind: SubscriptionEventType::Updated,
                subscription: StripeSubscriptionSnapshot {
                    stripe_subscription_id: "sub_1".to_owned(),
                    status: "past_due".to_owned(),
                    current_period_end: Some(datetime!(2025-02-15 00:00 UTC)),
                },
            }),
        },
        serde_json::json!({
            "_tag": "StripeWebhookIngested",
            "stripeEvent": {
                "eventId": "evt_1",
                "type": "customer.subscription.updated",
                "subscription": {
                    "stripeSubscriptionId": "sub_1",
                    "status": "past_due",
                    "currentPeriodEnd": "2025-02-15T00:00:00Z",
                },
            },
        }),
    );
    round_trips(
        &StripeWebhookIngested {
            stripe_event: StripeWebhookEvent::Invoice(StripeInvoiceWebhookEvent {
                event_id: "evt_2".to_owned(),
                kind: InvoiceEventType::PaymentFailed,
                invoice: StripeInvoiceReference {
                    stripe_subscription_id: None,
                },
            }),
        },
        serde_json::json!({
            "_tag": "StripeWebhookIngested",
            "stripeEvent": {
                "eventId": "evt_2",
                "type": "invoice.payment_failed",
                "invoice": { "stripeSubscriptionId": null },
            },
        }),
    );
    round_trips(
        &StripeWebhookIngested {
            stripe_event: StripeWebhookEvent::Unknown(StripeUnknownWebhookEvent {
                event_id: "evt_3".to_owned(),
                kind: UnknownEventType::Unknown,
            }),
        },
        serde_json::json!({
            "_tag": "StripeWebhookIngested",
            "stripeEvent": { "eventId": "evt_3", "type": "unknown" },
        }),
    );
}
