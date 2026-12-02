use std::sync::{Arc, Mutex, PoisonError};

use billing_application::commands::sync_subscription::command::SyncSubscriptionCommand;
use billing_domain::webhook_event::events::{
    InvoiceEventType, StripeInvoiceReference, StripeInvoiceWebhookEvent,
    StripeSubscriptionSnapshot, StripeSubscriptionWebhookEvent, StripeUnknownWebhookEvent,
    StripeWebhookEvent, StripeWebhookIngested, SubscriptionEventType, UnknownEventType,
};
use cqrs::{AnyEvent, Dispatcher, DispatcherOptions, handler, handlers_of};
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;

use super::event_adapter::subscribe_stripe_webhook_event_adapter;

const STRIPE_SUBSCRIPTION: &str = "sub_test";

cqrs::command_group! {
    struct SyncCommands;
    struct SyncHandlers {
        sync_subscription: SyncSubscriptionCommand,
    }
}

type Synced = Arc<Mutex<Vec<SyncSubscriptionCommand>>>;

fn subscription_event(kind: SubscriptionEventType, status: &str) -> StripeWebhookEvent {
    StripeWebhookEvent::Subscription(StripeSubscriptionWebhookEvent {
        event_id: format!("evt_test_{}", kind.as_str()),
        kind,
        subscription: StripeSubscriptionSnapshot {
            stripe_subscription_id: STRIPE_SUBSCRIPTION.to_owned(),
            status: status.to_owned(),
            current_period_end: None,
        },
    })
}

/// Publishes inside a unit of work, as the ingesting command would, and reads back the syncs.
async fn dispatch_and_read_commands(
    stripe_event: StripeWebhookEvent,
) -> Vec<SyncSubscriptionCommand> {
    let unit_of_work = PassThroughUnitOfWork::new();
    let event_bus = unit_of_work.event_bus();
    let synced: Synced = Arc::default();
    let recorded = Arc::clone(&synced);
    let dispatcher = Dispatcher::<SyncCommands>::new(
        handlers_of(SyncHandlers {
            sync_subscription: handler(move |command: SyncSubscriptionCommand| {
                recorded
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(command);
                async { Ok(()) }
            }),
        }),
        DispatcherOptions::new(),
    );
    subscribe_stripe_webhook_event_adapter(&event_bus, &dispatcher);
    unit_of_work
        .run(async move {
            event_bus
                .dispatch(vec![AnyEvent::new(StripeWebhookIngested { stripe_event })])
                .await
        })
        .await
        .unwrap();
    synced
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

#[tokio::test]
async fn on_customer_subscription_updated_dispatches_sync_subscription_command_with_the_reported_status()
 {
    assert_eq!(
        dispatch_and_read_commands(subscription_event(SubscriptionEventType::Updated, "active"))
            .await,
        vec![SyncSubscriptionCommand {
            stripe_subscription_id: STRIPE_SUBSCRIPTION.to_owned(),
            status: "active".to_owned(),
            current_period_end: None,
        }]
    );
}

#[tokio::test]
async fn on_customer_subscription_deleted_maps_status_to_canceled() {
    let commands = dispatch_and_read_commands(subscription_event(
        SubscriptionEventType::Deleted,
        "past_due",
    ))
    .await;

    assert_eq!(
        commands
            .iter()
            .map(|command| command.status.as_str())
            .collect::<Vec<_>>(),
        vec!["canceled"]
    );
}

#[tokio::test]
async fn on_invoice_paid_dispatches_nothing() {
    let commands =
        dispatch_and_read_commands(StripeWebhookEvent::Invoice(StripeInvoiceWebhookEvent {
            event_id: "evt_test_invoice_paid".to_owned(),
            kind: InvoiceEventType::Paid,
            invoice: StripeInvoiceReference {
                stripe_subscription_id: None,
            },
        }))
        .await;

    assert_eq!(commands, vec![]);
}

#[tokio::test]
async fn on_unknown_event_type_dispatches_nothing() {
    let commands =
        dispatch_and_read_commands(StripeWebhookEvent::Unknown(StripeUnknownWebhookEvent {
            event_id: "evt_test_unknown".to_owned(),
            kind: UnknownEventType::Unknown,
        }))
        .await;

    assert_eq!(commands, vec![]);
}
