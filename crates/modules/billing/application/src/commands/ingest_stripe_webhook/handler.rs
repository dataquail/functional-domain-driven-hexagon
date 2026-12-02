use billing_domain::ports::clients::billing_gateway_client::{BillingGateway, VerifyWebhookInput};
use billing_domain::ports::repositories::webhook_event_repository::WebhookEventRepository;
use billing_domain::webhook_event::errors::InsertWebhookEventError;
use billing_domain::webhook_event::events::StripeWebhookIngested;
use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ports::DomainEventBus;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{IngestStripeWebhookCommand, IngestStripeWebhookError};

/// Verifies outside the unit of work, so a bad signature claims no row. The insert is the claim
/// (no find-then-insert race): a redelivery short-circuits without a second event.
#[tracing::instrument(name = "ingestStripeWebhookHandler", skip_all)]
pub async fn ingest_stripe_webhook_handler(
    gateway: &dyn BillingGateway,
    webhook_events: &dyn WebhookEventRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    command: IngestStripeWebhookCommand,
) -> HandlerResult<IngestStripeWebhookCommand> {
    let stripe_event = gateway
        .verify_and_parse_webhook(VerifyWebhookInput {
            payload: command.payload,
            signature: command.signature,
        })
        .await
        .map_err(IngestStripeWebhookError::from)?;
    async move {
        match webhook_events.insert_one(stripe_event.event_id()).await {
            Ok(()) => {}
            Err(Failure::Expected(InsertWebhookEventError::WebhookEventAlreadyRecorded(_))) => {
                return Ok(());
            }
            Err(Failure::Expected(InsertWebhookEventError::PersistenceUnavailable(error))) => {
                return Err(IngestStripeWebhookError::from(error).into());
            }
            Err(Failure::Defect(defect)) => return Err(Failure::Defect(defect)),
        }
        event_bus
            .dispatch(vec![AnyEvent::new(StripeWebhookIngested { stripe_event })])
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await
}
