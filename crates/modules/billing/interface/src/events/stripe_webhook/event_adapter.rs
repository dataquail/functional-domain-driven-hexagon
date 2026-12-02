use billing_application::commands::sync_subscription::command::SyncSubscriptionCommand;
use billing_domain::webhook_event::events::{
    StripeSubscriptionSnapshot, StripeWebhookEvent, StripeWebhookIngested, SubscriptionEventType,
};
use cqrs::{Dispatcher, EventBus, EventResult, Failure, Group, InGroup};

const CANCELED: &str = "canceled";

/// Immediate, in the ingesting command's transaction: a failed sync rolls the claim back, so
/// Stripe's retry gets another go. `deleted` is Stripe's word for a canceled subscription;
/// invoice and unknown events claim no domain action.
pub fn subscribe_stripe_webhook_event_adapter<G: Group>(
    event_bus: &EventBus,
    commands: &Dispatcher<G>,
) where
    SyncSubscriptionCommand: InGroup<G>,
{
    let commands = commands.clone();
    event_bus.subscribe(move |event: StripeWebhookIngested| {
        let commands = commands.clone();
        async move {
            let StripeWebhookEvent::Subscription(event) = event.stripe_event else {
                return Ok(());
            };
            let status = match event.kind {
                SubscriptionEventType::Deleted => CANCELED.to_owned(),
                SubscriptionEventType::Created | SubscriptionEventType::Updated => {
                    event.subscription.status.clone()
                }
            };
            sync_subscription(commands, event.subscription, status).await
        }
    });
}

async fn sync_subscription<G: Group>(
    commands: Dispatcher<G>,
    subscription: StripeSubscriptionSnapshot,
    status: String,
) -> EventResult
where
    SyncSubscriptionCommand: InGroup<G>,
{
    commands
        .execute(SyncSubscriptionCommand {
            stripe_subscription_id: subscription.stripe_subscription_id,
            status,
            current_period_end: subscription.current_period_end,
        })
        .await
        .map_err(Failure::or_die)
}
