use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::subscription::root_ops::{ApplyStatusInput, apply_status};
use billing_domain::subscription::specification::with_stripe_subscription_id;
use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ports::{Clock, DomainEventBus};
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::SyncSubscriptionCommand;

/// An out-of-order delivery (a status for a subscription not seen yet) finds no row and is
/// dropped; the eventual `created` delivery brings the row back in step.
#[tracing::instrument(name = "syncSubscriptionHandler", skip_all)]
pub async fn sync_subscription_handler(
    subscriptions: &dyn SubscriptionRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    command: SyncSubscriptionCommand,
) -> HandlerResult<SyncSubscriptionCommand> {
    async move {
        let Some(found) = subscriptions
            .find_one(&with_stripe_subscription_id(command.stripe_subscription_id))
            .await?
        else {
            return Ok(());
        };
        let outcome = apply_status(
            &found,
            ApplyStatusInput {
                status: command.status,
                current_period_end: command.current_period_end,
                now: clock.now(),
            },
        );
        subscriptions.update_one(&outcome.subscription).await?;
        event_bus
            .dispatch(outcome.events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await
}
