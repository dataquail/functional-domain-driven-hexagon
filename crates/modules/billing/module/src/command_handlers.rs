use std::sync::Arc;

use billing_application::commands::cancel_subscription::command::CancelSubscriptionCommand;
use billing_application::commands::cancel_subscription::handler::cancel_subscription_handler;
use billing_application::commands::ingest_stripe_webhook::command::IngestStripeWebhookCommand;
use billing_application::commands::ingest_stripe_webhook::handler::ingest_stripe_webhook_handler;
use billing_application::commands::start_subscription::command::StartSubscriptionCommand;
use billing_application::commands::start_subscription::handler::start_subscription_handler;
use billing_application::commands::sync_subscription::command::SyncSubscriptionCommand;
use billing_application::commands::sync_subscription::handler::sync_subscription_handler;
use billing_application::commands::{BillingCommandGroup, BillingCommandHandlers};
use billing_domain::ports::clients::billing_gateway_client::BillingGateway;
use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::ports::repositories::webhook_event_repository::WebhookEventRepository;
use cqrs::{Dispatcher, DispatcherOptions, EventBus, SpanAttributes, handler, handlers_of};
use kernel::ports::{Clock, Crypto};
use unit_of_work::UnitOfWork;

/// A webhook's payload and signature are Stripe's to keep, so neither is an attribute.
fn span_attributes() -> SpanAttributes<BillingCommandGroup> {
    SpanAttributes::new()
        .with(|command: &StartSubscriptionCommand| {
            vec![(
                "organization.id",
                command.organization_id.to_string().into(),
            )]
        })
        .with(|command: &CancelSubscriptionCommand| {
            vec![(
                "organization.id",
                command.organization_id.to_string().into(),
            )]
        })
        .with(|command: &SyncSubscriptionCommand| {
            vec![
                (
                    "billing.stripe.subscription.id",
                    command.stripe_subscription_id.clone().into(),
                ),
                ("billing.subscription.status", command.status.clone().into()),
            ]
        })
}

pub struct BillingCommandDependencies {
    pub subscriptions: Arc<dyn SubscriptionRepository>,
    pub webhook_events: Arc<dyn WebhookEventRepository>,
    pub gateway: Arc<dyn BillingGateway>,
    pub event_bus: EventBus,
    pub unit_of_work: UnitOfWork,
    pub clock: Arc<dyn Clock>,
    pub crypto: Arc<dyn Crypto>,
}

/// This module's slice of the write-side dispatch surface.
pub fn billing_commands(
    dependencies: BillingCommandDependencies,
) -> Dispatcher<BillingCommandGroup> {
    let deps = Arc::new(dependencies);
    let (start, cancel, ingest, sync) = (
        Arc::clone(&deps),
        Arc::clone(&deps),
        Arc::clone(&deps),
        deps,
    );
    Dispatcher::new(
        handlers_of(BillingCommandHandlers {
            start_subscription: handler(move |command: StartSubscriptionCommand| {
                let deps = Arc::clone(&start);
                async move {
                    start_subscription_handler(
                        &*deps.subscriptions,
                        &*deps.gateway,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        &*deps.clock,
                        &*deps.crypto,
                        command,
                    )
                    .await
                }
            }),
            cancel_subscription: handler(move |command: CancelSubscriptionCommand| {
                let deps = Arc::clone(&cancel);
                async move {
                    cancel_subscription_handler(
                        &*deps.subscriptions,
                        &*deps.gateway,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        &*deps.clock,
                        command,
                    )
                    .await
                }
            }),
            ingest_stripe_webhook: handler(move |command: IngestStripeWebhookCommand| {
                let deps = Arc::clone(&ingest);
                async move {
                    ingest_stripe_webhook_handler(
                        &*deps.gateway,
                        &*deps.webhook_events,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        command,
                    )
                    .await
                }
            }),
            sync_subscription: handler(move |command: SyncSubscriptionCommand| {
                let deps = Arc::clone(&sync);
                async move {
                    sync_subscription_handler(
                        &*deps.subscriptions,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        &*deps.clock,
                        command,
                    )
                    .await
                }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
