use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use cqrs::{Envelope, EventBus};
use futures::future::BoxFuture;
use tracing::Instrument;
use unit_of_work::{DeliveryLedger, DeliveryOutcome, UnitOfWork, deliver_once};

use crate::events::domain_event_queue::DomainEventQueue;

/// Whether `deliver_once` ended the envelope's journey well; anything else stays in the outbox.
pub async fn delivered(
    bus: &EventBus,
    unit_of_work: &UnitOfWork,
    ledger: &dyn DeliveryLedger,
    envelope: &Envelope,
) -> bool {
    matches!(
        deliver_once(bus, unit_of_work, ledger, envelope).await,
        DeliveryOutcome::Delivered | DeliveryOutcome::AlreadyDelivered
    )
}

type Deliver = Arc<dyn Fn(Envelope) -> BoxFuture<'static, bool> + Send + Sync>;

/// The queue of the test runtime and the native platform: `send` delivers each envelope at once,
/// in this process. Delivering needs the unit of work, which needs this queue, so the consumer
/// is attached after both are built — and detached when the runtime is dropped.
#[derive(Default)]
pub struct InProcessDomainEventQueueLive {
    consumer: Mutex<Option<Deliver>>,
}

impl InProcessDomainEventQueueLive {
    pub fn new() -> Self {
        Self::default()
    }

    /// Installs the consumer: answers whether the envelope was delivered (or already had been).
    pub fn attach(
        &self,
        deliver: impl Fn(Envelope) -> BoxFuture<'static, bool> + Send + Sync + 'static,
    ) {
        *self.consumer.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(deliver));
    }

    /// The consumer `deliver_once` gives: one delivery per envelope, in its own unit of work.
    pub fn attach_delivery(
        &self,
        bus: EventBus,
        unit_of_work: UnitOfWork,
        ledger: Arc<dyn DeliveryLedger>,
    ) {
        self.attach(move |envelope: Envelope| {
            let (bus, unit_of_work, ledger) =
                (bus.clone(), unit_of_work.clone(), Arc::clone(&ledger));
            Box::pin(async move { delivered(&bus, &unit_of_work, &*ledger, &envelope).await })
        });
    }

    pub fn detach(&self) {
        self.consumer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }
}

#[async_trait]
impl DomainEventQueue for InProcessDomainEventQueueLive {
    async fn send(&self, envelopes: &[Envelope]) -> Vec<Envelope> {
        let consumer = self
            .consumer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(deliver) = consumer else {
            tracing::error!("InProcessDomainEventQueue: no consumer attached");
            return envelopes.to_vec();
        };
        let mut unsent = Vec::new();
        for envelope in envelopes {
            let delivered = deliver(envelope.clone())
                .instrument(tracing::info_span!("InProcessDomainEventQueue.send"))
                .await;
            if !delivered {
                unsent.push(envelope.clone());
            }
        }
        unsent
    }
}
