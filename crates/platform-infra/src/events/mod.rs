//! Durable after-commit delivery: the outbox, the delivery ledger, the queue that relays
//! envelopes, the sweeper that re-relays stranded ones, and the consumer that delivers them.

mod cloudflare_queue_batches;
mod delivery_ledger_live;
mod domain_event_consumer;
mod domain_event_queue;
mod in_process_domain_event_queue_live;
mod outbox_sweeper;
mod outbox_transport_live;

pub use cloudflare_queue_batches::{
    QUEUE_LIMITS, QueueBatches, QueueLimits, send_in_batches, to_queue_batches,
};
pub use delivery_ledger_live::DeliveryLedgerLive;
pub use domain_event_consumer::{
    DeadLetteredDomainEvent, QueueMessage, consume_domain_events, report_dead_letters,
    retry_delay_seconds,
};
pub use domain_event_queue::DomainEventQueue;
pub use in_process_domain_event_queue_live::{InProcessDomainEventQueueLive, delivered};
pub use outbox_sweeper::{OUTBOX_BATCH_SIZE, OUTBOX_MAX_ATTEMPTS, sweep_outbox, to_envelope};
pub use outbox_transport_live::OutboxTransportLive;

#[cfg(test)]
mod cloudflare_queue_batches_test;
#[cfg(test)]
mod delivery_ledger_live_integration_test;
#[cfg(test)]
mod domain_event_consumer_test;
#[cfg(test)]
mod outbox_transport_live_integration_test;
