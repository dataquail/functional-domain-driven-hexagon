//! In-memory stand-ins for a host's datastore, behind the `testing` feature.

use std::collections::HashSet;
use std::ops::Deref;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use cqrs::{Defect, Envelope, EventBus};
use uuid::Uuid;

use crate::durable::{DeliveryLedger, DurableTransport};
use crate::errors::{DriverError, PersistenceUnavailable};
use crate::transaction_driver::TransactionDriver;
use crate::unit_of_work::{UnitOfWork, in_unit_of_work};

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the in-memory driver was asked to do, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriverCall {
    Begin,
    Commit,
    Rollback,
    Savepoint(usize),
    ReleaseSavepoint(usize),
    RollbackToSavepoint(usize),
}

/// A driver that opens no real scope and records every call. Its handle is a scope number.
#[derive(Default)]
pub struct InMemoryDriver {
    calls: Mutex<Vec<DriverCall>>,
    next_scope: AtomicU64,
}

impl InMemoryDriver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn calls(&self) -> Vec<DriverCall> {
        locked(&self.calls).clone()
    }

    fn note(&self, call: DriverCall) -> Result<(), DriverError> {
        locked(&self.calls).push(call);
        Ok(())
    }
}

#[async_trait]
impl TransactionDriver for Arc<InMemoryDriver> {
    type Handle = u64;

    async fn begin(&self) -> Result<u64, DriverError> {
        self.note(DriverCall::Begin)?;
        Ok(self.next_scope.fetch_add(1, Ordering::SeqCst) + 1)
    }

    async fn commit(&self, _: u64) -> Result<(), DriverError> {
        self.note(DriverCall::Commit)
    }

    async fn rollback(&self, _: u64) -> Result<(), DriverError> {
        self.note(DriverCall::Rollback)
    }

    async fn savepoint(&self, _: &u64, depth: usize) -> Result<(), DriverError> {
        self.note(DriverCall::Savepoint(depth))
    }

    async fn release_savepoint(&self, _: &u64, depth: usize) -> Result<(), DriverError> {
        self.note(DriverCall::ReleaseSavepoint(depth))
    }

    async fn rollback_to_savepoint(&self, _: &u64, depth: usize) -> Result<(), DriverError> {
        self.note(DriverCall::RollbackToSavepoint(depth))
    }
}

/// A driver whose every scope fails the way a host adapter would report it.
pub struct FailingDriver(pub DriverError);

#[async_trait]
impl TransactionDriver for FailingDriver {
    type Handle = ();

    async fn begin(&self) -> Result<(), DriverError> {
        Err(self.0.clone())
    }

    async fn commit(&self, (): ()) -> Result<(), DriverError> {
        Err(self.0.clone())
    }

    async fn rollback(&self, (): ()) -> Result<(), DriverError> {
        Err(self.0.clone())
    }

    async fn savepoint(&self, (): &(), _: usize) -> Result<(), DriverError> {
        Err(self.0.clone())
    }

    async fn release_savepoint(&self, (): &(), _: usize) -> Result<(), DriverError> {
        Err(self.0.clone())
    }

    async fn rollback_to_savepoint(&self, (): &(), _: usize) -> Result<(), DriverError> {
        Err(self.0.clone())
    }
}

/// The real boundary over the in-memory driver: real re-entrancy, real after-commit ordering,
/// real discard-on-rollback, no datastore. Derefs to the [`UnitOfWork`] a use case is given.
pub struct PassThroughUnitOfWork {
    unit_of_work: UnitOfWork,
    driver: Arc<InMemoryDriver>,
}

impl Default for PassThroughUnitOfWork {
    fn default() -> Self {
        let driver = Arc::new(InMemoryDriver::new());
        Self {
            unit_of_work: UnitOfWork::new(Arc::clone(&driver)),
            driver,
        }
    }
}

impl PassThroughUnitOfWork {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn unit_of_work(&self) -> UnitOfWork {
        self.unit_of_work.clone()
    }

    /// An event bus whose after-commit subscriptions wait for this boundary's commit.
    pub fn event_bus(&self) -> EventBus {
        self.unit_of_work.event_bus_builder().build()
    }

    pub fn driver(&self) -> &InMemoryDriver {
        &self.driver
    }
}

impl Deref for PassThroughUnitOfWork {
    type Target = UnitOfWork;

    fn deref(&self) -> &UnitOfWork {
        &self.unit_of_work
    }
}

/// When a transport call ran, relative to the transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    InTransaction,
    AfterCommit,
}

fn phase() -> Phase {
    if in_unit_of_work() {
        Phase::InTransaction
    } else {
        Phase::AfterCommit
    }
}

/// A transport that keeps what it is handed and when; it delivers nothing. A test that wants
/// delivery hands a flushed envelope to `deliver_once` itself.
#[derive(Default)]
pub struct RecordingTransport {
    enqueued: Mutex<Vec<(Phase, Envelope)>>,
    flushed: Mutex<Vec<(Phase, Envelope)>>,
    failing_flush: Option<String>,
}

impl RecordingTransport {
    pub fn new() -> Self {
        Self::default()
    }

    /// A transport whose flush always fails with this message.
    pub fn failing_flush(message: impl Into<String>) -> Self {
        Self {
            failing_flush: Some(message.into()),
            ..Self::default()
        }
    }

    pub fn enqueued(&self) -> Vec<(Phase, Envelope)> {
        locked(&self.enqueued).clone()
    }

    pub fn flushed(&self) -> Vec<(Phase, Envelope)> {
        locked(&self.flushed).clone()
    }
}

#[async_trait]
impl DurableTransport for RecordingTransport {
    async fn enqueue(&self, envelopes: &[Envelope]) -> Result<(), Defect> {
        let when = phase();
        locked(&self.enqueued).extend(envelopes.iter().cloned().map(|envelope| (when, envelope)));
        Ok(())
    }

    async fn flush(&self, envelopes: &[Envelope]) -> Result<(), Defect> {
        if let Some(message) = &self.failing_flush {
            return Err(Defect::msg(message.clone()));
        }
        let when = phase();
        locked(&self.flushed).extend(envelopes.iter().cloned().map(|envelope| (when, envelope)));
        Ok(())
    }
}

/// A ledger held in memory. Its claims survive a rolled-back unit of work, which a real one's
/// must not — so it proves a redelivery is skipped, and nothing about a retry after a failure.
#[derive(Default)]
pub struct InMemoryDeliveryLedger {
    claimed: Mutex<HashSet<(Uuid, String)>>,
}

impl InMemoryDeliveryLedger {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl DeliveryLedger for InMemoryDeliveryLedger {
    async fn claim(&self, event_id: Uuid, handler: &str) -> Result<bool, PersistenceUnavailable> {
        Ok(locked(&self.claimed).insert((event_id, handler.to_owned())))
    }
}
