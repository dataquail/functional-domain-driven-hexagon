pub mod cancel_subscription;
pub mod ingest_stripe_webhook;
pub mod start_subscription;
pub mod sync_subscription;

cqrs::command_group! {
    pub struct BillingCommandGroup;
    pub struct BillingCommandHandlers {
        start_subscription: start_subscription::command::StartSubscriptionCommand,
        cancel_subscription: cancel_subscription::command::CancelSubscriptionCommand,
        ingest_stripe_webhook: ingest_stripe_webhook::command::IngestStripeWebhookCommand,
        sync_subscription: sync_subscription::command::SyncSubscriptionCommand,
    }
}
