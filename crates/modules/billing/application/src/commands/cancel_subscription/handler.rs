use billing_domain::ports::clients::billing_gateway_client::{
    BillingGateway, CancelSubscriptionInput,
};
use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::subscription::errors::SubscriptionNotFound;
use billing_domain::subscription::root_ops::cancel;
use billing_domain::subscription::specification::for_organization;
use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ports::{Clock, DomainEventBus};
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{CancelSubscriptionCommand, CancelSubscriptionError, CanceledSubscription};

/// The provider is canceled first: should the local update then fail, the provider's own
/// cancellation webhook brings the row back in step.
#[tracing::instrument(name = "cancelSubscriptionHandler", skip_all)]
pub async fn cancel_subscription_handler(
    subscriptions: &dyn SubscriptionRepository,
    gateway: &dyn BillingGateway,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    command: CancelSubscriptionCommand,
) -> HandlerResult<CancelSubscriptionCommand> {
    let existing = subscriptions
        .find_one(&for_organization(command.organization_id))
        .await
        .map_err(|failure| failure.map_expected(CancelSubscriptionError::from))?
        .ok_or_else(|| {
            CancelSubscriptionError::from(SubscriptionNotFound {
                organization_id: command.organization_id,
            })
        })?;
    gateway
        .cancel_subscription(CancelSubscriptionInput {
            stripe_subscription_id: existing.stripe_subscription_id.clone(),
        })
        .await
        .map_err(CancelSubscriptionError::from)?;
    let outcome = cancel(&existing, clock.now());
    let subscription = outcome.subscription;
    let events = outcome.events;
    async {
        subscriptions
            .update_one(&subscription)
            .await
            .map_err(|failure| failure.map_expected(CancelSubscriptionError::from))?;
        event_bus
            .dispatch(events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await?;
    Ok(CanceledSubscription(subscription))
}
