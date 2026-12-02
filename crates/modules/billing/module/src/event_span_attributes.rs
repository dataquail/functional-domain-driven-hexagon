use billing_domain::subscription::events::{
    SubscriptionCanceled, SubscriptionStarted, SubscriptionStatusChanged,
};
use billing_domain::webhook_event::events::StripeWebhookIngested;
use cqrs::EventSpanAttributes;

pub fn billing_event_span_attributes() -> EventSpanAttributes {
    EventSpanAttributes::new()
        .with(|event: &SubscriptionStarted| {
            vec![
                ("subscription.id", event.subscription_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
                (
                    "subscription.stripe_id",
                    event.stripe_subscription_id.clone().into(),
                ),
                ("subscription.status", event.status.clone().into()),
            ]
        })
        .with(|event: &SubscriptionStatusChanged| {
            vec![
                ("subscription.id", event.subscription_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
                ("subscription.status", event.status.clone().into()),
                (
                    "subscription.previous_status",
                    event.previous_status.clone().into(),
                ),
            ]
        })
        .with(|event: &SubscriptionCanceled| {
            vec![
                ("subscription.id", event.subscription_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
            ]
        })
        .with(|event: &StripeWebhookIngested| {
            vec![
                (
                    "stripe.event.id",
                    event.stripe_event.event_id().to_owned().into(),
                ),
                ("stripe.event.type", event.stripe_event.type_name().into()),
            ]
        })
}
