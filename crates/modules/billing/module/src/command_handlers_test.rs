use billing_application::commands::BillingCommandGroup;
use billing_application::commands::cancel_subscription::command::CancelSubscriptionCommand;
use billing_application::commands::ingest_stripe_webhook::command::IngestStripeWebhookCommand;
use billing_application::commands::start_subscription::command::StartSubscriptionCommand;
use billing_application::commands::sync_subscription::command::SyncSubscriptionCommand;
use cqrs::testing::check_serializable;
use pretty_assertions::assert_eq;

#[test]
fn every_billing_command_can_travel_as_json() {
    let problems = check_serializable::<BillingCommandGroup>()
        .message::<StartSubscriptionCommand>()
        .message::<CancelSubscriptionCommand>()
        .message::<IngestStripeWebhookCommand>()
        .message::<SyncSubscriptionCommand>()
        .finish();

    assert_eq!(problems, vec![]);
}
