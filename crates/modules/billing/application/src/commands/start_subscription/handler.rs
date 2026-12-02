use billing_domain::ports::clients::billing_gateway_client::{
    BillingGateway, CreateCustomerInput, CreateSubscriptionInput,
};
use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::subscription::errors::SubscriptionAlreadyExistsForOrganization;
use billing_domain::subscription::id::SubscriptionId;
use billing_domain::subscription::root_ops::{CreateInput, create};
use billing_domain::subscription::specification::for_organization;
use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ports::{Clock, Crypto, DomainEventBus};
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{StartSubscriptionCommand, StartSubscriptionError, StartedSubscription};

/// The provider calls run outside the unit of work: a failed insert after them orphans a
/// provider-side customer, which reconciliation (out of scope) would have to catch.
#[tracing::instrument(name = "startSubscriptionHandler", skip_all)]
pub async fn start_subscription_handler(
    subscriptions: &dyn SubscriptionRepository,
    gateway: &dyn BillingGateway,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    crypto: &dyn Crypto,
    command: StartSubscriptionCommand,
) -> HandlerResult<StartSubscriptionCommand> {
    let existing = subscriptions
        .find_one(&for_organization(command.organization_id))
        .await
        .map_err(|failure| failure.map_expected(StartSubscriptionError::from))?;
    if existing.is_some() {
        return Err(
            StartSubscriptionError::from(SubscriptionAlreadyExistsForOrganization {
                organization_id: command.organization_id,
            })
            .into(),
        );
    }
    let customer = gateway
        .create_customer(CreateCustomerInput {
            organization_id: command.organization_id,
            email: None,
        })
        .await
        .map_err(StartSubscriptionError::from)?;
    let state = gateway
        .create_subscription(CreateSubscriptionInput {
            stripe_customer_id: customer.stripe_customer_id.clone(),
        })
        .await
        .map_err(StartSubscriptionError::from)?;
    let outcome = create(CreateInput {
        id: SubscriptionId::new(crypto.random_uuid_v4()),
        organization_id: command.organization_id,
        stripe_customer_id: customer.stripe_customer_id,
        stripe_subscription_id: state.stripe_subscription_id,
        status: state.status,
        current_period_end: state.current_period_end,
        now: clock.now(),
    });
    let subscription = outcome.subscription;
    let events = outcome.events;
    async {
        subscriptions
            .insert_one(&subscription)
            .await
            .map_err(|failure| failure.map_expected(StartSubscriptionError::from))?;
        event_bus
            .dispatch(events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await?;
    Ok(StartedSubscription(subscription))
}
