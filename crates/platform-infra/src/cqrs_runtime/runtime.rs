use std::sync::{Arc, Weak};
use std::time::Duration;

use cqrs::{
    BroadcastUnhandledFailures, BusOptions, CommandBus, Defect, DispatchTable, Envelope, EventBus,
    EventSpanAttributes, QueryBus, Read, WiringError, Write, make_command_bus, make_query_bus,
    make_unhandled_failures, merge_dispatch_tables,
};
use database::Database;
use unit_of_work::{DeliveryLedger, UnitOfWork, make_durable_unit_of_work};

use crate::database::TransactionDriverLive;
use crate::events::{
    DeliveryLedgerLive, DomainEventQueue, InProcessDomainEventQueueLive, OutboxTransportLive,
    delivered, sweep_outbox,
};

/// Where relayed envelopes go: delivered in this process (tests, the native platform), or handed
/// to a queue the platform consumes (a Cloudflare Queue).
#[derive(Clone)]
pub enum EventQueue {
    InProcess,
    External(Arc<dyn DomainEventQueue>),
}

pub struct CqrsRuntimeOptions {
    pub event_span_attributes: EventSpanAttributes,
    pub queue: EventQueue,
}

impl Default for CqrsRuntimeOptions {
    fn default() -> Self {
        Self {
            event_span_attributes: EventSpanAttributes::new(),
            queue: EventQueue::InProcess,
        }
    }
}

struct Core {
    database: Database,
    unit_of_work: UnitOfWork,
    event_bus: EventBus,
    unhandled_failures: Arc<BroadcastUnhandledFailures>,
    delivery_ledger: Arc<DeliveryLedgerLive>,
    transport: Arc<OutboxTransportLive>,
}

/// The durable unit of work, the one event bus, `UnhandledFailures`, the delivery ledger and the
/// outbox. Build it first, hand its unit of work and event bus to the modules, then build the
/// command and query buses over the dispatch tables they return.
#[derive(Clone)]
pub struct CqrsRuntime {
    core: Arc<Core>,
}

impl CqrsRuntime {
    pub fn new(database: Database, options: CqrsRuntimeOptions) -> Self {
        let in_process = match &options.queue {
            EventQueue::InProcess => Some(Arc::new(InProcessDomainEventQueueLive::new())),
            EventQueue::External(_) => None,
        };
        let queue: Arc<dyn DomainEventQueue> = match (&options.queue, &in_process) {
            (EventQueue::External(queue), _) => Arc::clone(queue),
            (EventQueue::InProcess, Some(in_process)) => in_process.clone(),
            (EventQueue::InProcess, None) => Arc::new(InProcessDomainEventQueueLive::new()),
        };
        let transport = Arc::new(OutboxTransportLive::new(database.clone(), queue));
        let unit_of_work = make_durable_unit_of_work(
            TransactionDriverLive::new(database.clone()),
            transport.clone(),
        );
        let unhandled_failures = make_unhandled_failures();
        let event_bus = unit_of_work
            .event_bus_builder()
            .span_attributes(options.event_span_attributes)
            .unhandled_failures(unhandled_failures.clone())
            .build();
        let core = Arc::new(Core {
            delivery_ledger: Arc::new(DeliveryLedgerLive::new(database.clone())),
            database,
            unit_of_work,
            event_bus,
            unhandled_failures,
            transport,
        });
        if let Some(in_process) = in_process {
            attach_weakly(&in_process, Arc::downgrade(&core));
        }
        Self { core }
    }

    pub fn database(&self) -> &Database {
        &self.core.database
    }

    pub fn unit_of_work(&self) -> &UnitOfWork {
        &self.core.unit_of_work
    }

    pub fn event_bus(&self) -> &EventBus {
        &self.core.event_bus
    }

    pub fn unhandled_failures(&self) -> &Arc<BroadcastUnhandledFailures> {
        &self.core.unhandled_failures
    }

    pub fn delivery_ledger(&self) -> Arc<dyn DeliveryLedger> {
        self.core.delivery_ledger.clone()
    }

    pub fn transport(&self) -> &Arc<OutboxTransportLive> {
        &self.core.transport
    }

    /// Merges the modules' command tables; every tag of every `declared_in` group must be routed.
    pub fn command_bus(
        &self,
        tables: impl IntoIterator<Item = DispatchTable<Write>>,
        options: BusOptions<Write>,
    ) -> Result<CommandBus, WiringError> {
        Ok(make_command_bus(merge_dispatch_tables(tables)?, options)?)
    }

    /// Merges the modules' query tables. A policy-query group is reached only through its
    /// consumers' ACL adapters, so it belongs in no `declared_in`.
    pub fn query_bus(
        &self,
        tables: impl IntoIterator<Item = DispatchTable<Read>>,
        options: BusOptions<Read>,
    ) -> Result<QueryBus, WiringError> {
        Ok(make_query_bus(merge_dispatch_tables(tables)?, options)?)
    }

    /// Re-relays outbox rows a failed relay left behind (the `* * * * *` cron).
    pub async fn sweep_outbox(&self, stale_after: Duration) -> Result<usize, Defect> {
        sweep_outbox(&self.core.database, &*self.core.transport, stale_after).await
    }
}

// The unit of work owns the queue through its transport, so the consumer must not own the unit
// of work back.
fn attach_weakly(queue: &InProcessDomainEventQueueLive, core: Weak<Core>) {
    queue.attach(move |envelope: Envelope| {
        let core = core.upgrade();
        Box::pin(async move {
            let Some(core) = core else {
                return false;
            };
            delivered(
                &core.event_bus,
                &core.unit_of_work,
                &*core.delivery_ledger,
                &envelope,
            )
            .await
        })
    });
}
