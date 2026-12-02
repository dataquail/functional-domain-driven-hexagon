use async_trait::async_trait;
use cqrs::{Defect, DeliveryFailure, Envelope, EventBus, UndeliverableReason};
use uuid::Uuid;

use crate::errors::PersistenceUnavailable;
use crate::unit_of_work::UnitOfWork;

/// The host's half of a transactional outbox. `enqueue` runs inside the publisher's transaction,
/// so envelopes commit or vanish with its work (a failure rolls the publisher back); `flush`
/// runs after commit, and a failure there is isolated and reported — a sweeper re-flushes.
#[async_trait]
pub trait DurableTransport: Send + Sync + 'static {
    async fn enqueue(&self, envelopes: &[Envelope]) -> Result<(), Defect>;
    async fn flush(&self, envelopes: &[Envelope]) -> Result<(), Defect>;
}

/// Which envelopes have been delivered. `claim` answers true exactly once per
/// `(event_id, handler)`, recording the claim in the open transaction: a handler that fails
/// rolls its claim back, one that commits keeps it.
#[async_trait]
pub trait DeliveryLedger: Send + Sync + 'static {
    async fn claim(&self, event_id: Uuid, handler: &str) -> Result<bool, PersistenceUnavailable>;
}

/// How one delivery ended. Everything but `Failed` is final: a queue consumer acks it.
#[derive(Debug, Clone)]
pub enum DeliveryOutcome {
    Delivered,
    AlreadyDelivered,
    UnknownSubscription,
    UndecodablePayload,
    Failed(Defect),
}

impl DeliveryOutcome {
    pub fn should_ack(&self) -> bool {
        !matches!(self, Self::Failed(_))
    }
}

/// Delivers one envelope the way a durable consumer must: its subscription runs in a unit of
/// work of its own, behind a ledger claim made in that same transaction, so a redelivered
/// envelope runs nothing. A failure has already been reported when this returns.
pub async fn deliver_once(
    bus: &EventBus,
    unit_of_work: &UnitOfWork,
    ledger: &dyn DeliveryLedger,
    envelope: &Envelope,
) -> DeliveryOutcome {
    let delivered = bus
        .deliver(envelope, |reaction| {
            unit_of_work.run_reaction(async move {
                let claimed = ledger
                    .claim(envelope.event_id, &envelope.handler)
                    .await
                    .map_err(Defect::new)?;
                if !claimed {
                    return Ok(false);
                }
                reaction.await?;
                Ok(true)
            })
        })
        .await;
    match delivered {
        Ok(true) => DeliveryOutcome::Delivered,
        Ok(false) => DeliveryOutcome::AlreadyDelivered,
        Err(DeliveryFailure::Undeliverable(undeliverable)) => match undeliverable.reason {
            UndeliverableReason::UnknownSubscription => DeliveryOutcome::UnknownSubscription,
            UndeliverableReason::UndecodablePayload => DeliveryOutcome::UndecodablePayload,
        },
        Err(DeliveryFailure::Failed(defect)) => DeliveryOutcome::Failed(defect),
    }
}
