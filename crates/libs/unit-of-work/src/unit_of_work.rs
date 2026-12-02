use std::any::Any;
use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use cqrs::{
    AnyEvent, Defect, DeferralSink, EventBus, EventBusBuilder, EventResult, Failure, Reaction,
    ReactionBoundary, UnhandledFailure, UnhandledFailureKind,
};
use futures::FutureExt;
use futures::future::BoxFuture;

use crate::durable::DurableTransport;
use crate::errors::{
    DriverError, EventDispatchedOutsideUnitOfWork, PersistenceUnavailable, RunError,
    TransactionFailed,
};
use crate::transaction_driver::{Erased, ErasedDriver, ErasedHandle, TransactionDriver};

type Deferred = Box<dyn FnOnce() -> BoxFuture<'static, ()> + Send>;

struct Scope {
    driver: Arc<dyn ErasedDriver>,
    handle: ErasedHandle,
    depth: AtomicUsize,
    deferred: Mutex<Vec<Deferred>>,
    abandoned: AtomicBool,
}

impl Scope {
    fn deferred(&self) -> std::sync::MutexGuard<'_, Vec<Deferred>> {
        self.deferred.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

tokio::task_local! {
    static SCOPE: Arc<Scope>;
}

/// Whether the current task is inside a unit of work.
pub fn in_unit_of_work() -> bool {
    SCOPE.try_with(|_| ()).is_ok()
}

/// The open scope's driver handle, for the host's data access to run its statements on.
/// `None` outside a unit of work, or when the scope's driver uses another handle type.
pub fn ambient_handle<H: Clone + 'static>() -> Option<H> {
    SCOPE
        .try_with(|scope| scope.handle.downcast_ref::<H>().cloned())
        .ok()
        .flatten()
}

enum Raw<E> {
    Body(E),
    Panic(Box<dyn Any + Send>),
    Driver(DriverError),
}

/// Rolls back a scope whose future was dropped mid-flight (a cancelled request).
struct RollbackOnDrop {
    scope: Option<Arc<Scope>>,
}

impl Drop for RollbackOnDrop {
    fn drop(&mut self) {
        let Some(scope) = self.scope.take() else {
            return;
        };
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                if let Err(error) = scope.driver.rollback(&scope.handle).await {
                    tracing::error!(%error, "rolling back an abandoned unit of work failed");
                }
            });
        }
    }
}

/// Marks the enclosing scope unusable when a nested scope is dropped mid-flight, since its
/// savepoint can no longer be rolled back in order.
struct AbandonOnDrop {
    scope: Option<Arc<Scope>>,
}

impl Drop for AbandonOnDrop {
    fn drop(&mut self) {
        if let Some(scope) = self.scope.take() {
            scope.abandoned.store(true, Ordering::SeqCst);
        }
    }
}

#[derive(Clone)]
enum Mode {
    InProcess,
    Durable(Arc<dyn DurableTransport>),
}

struct Inner {
    driver: Arc<dyn ErasedDriver>,
    mode: Mode,
}

/// The atomicity boundary a write-side use case declares once. Re-entrant: a run inside an open
/// scope opens a savepoint, whose failure rolls back only itself. After the outermost commit it
/// runs whatever the event bus deferred to it; a failed scope discards that.
#[derive(Clone)]
pub struct UnitOfWork {
    inner: Arc<Inner>,
}

/// Builds the in-process unit of work: after-commit reactions run in memory after commit.
pub fn make_unit_of_work(driver: impl TransactionDriver) -> UnitOfWork {
    UnitOfWork::new(driver)
}

/// Builds the durable unit of work: after-commit reactions become envelopes enqueued through
/// `transport` inside the transaction and flushed once it commits.
pub fn make_durable_unit_of_work(
    driver: impl TransactionDriver,
    transport: Arc<dyn DurableTransport>,
) -> UnitOfWork {
    UnitOfWork::durable(driver, transport)
}

impl UnitOfWork {
    pub fn new(driver: impl TransactionDriver) -> Self {
        Self::with_mode(driver, Mode::InProcess)
    }

    pub fn durable(driver: impl TransactionDriver, transport: Arc<dyn DurableTransport>) -> Self {
        Self::with_mode(driver, Mode::Durable(transport))
    }

    fn with_mode(driver: impl TransactionDriver, mode: Mode) -> Self {
        Self {
            inner: Arc::new(Inner {
                driver: Arc::new(Erased(driver)),
                mode,
            }),
        }
    }

    /// The sink to build the event bus with, so after-commit means after this boundary commits.
    pub fn deferral_sink(&self) -> Arc<dyn DeferralSink> {
        Arc::new(Sink {
            unit_of_work: self.clone(),
        })
    }

    /// An event-bus builder already wired to this boundary's sink.
    pub fn event_bus_builder(&self) -> EventBusBuilder {
        EventBus::builder().deferral_sink(self.deferral_sink())
    }

    /// The low-level escape hatch: the body's error comes back as itself, the boundary's as
    /// `TransactionFailed` / `PersistenceUnavailable`. A panic rolls back and resumes unwinding.
    pub async fn run<T, E, F>(&self, body: F) -> Result<T, RunError<E>>
    where
        F: Future<Output = Result<T, E>> + Send,
        T: Send,
        E: Send,
    {
        match self.run_raw(body).await {
            Ok(value) => Ok(value),
            Err(Raw::Body(error)) => Err(RunError::Body(error)),
            Err(Raw::Driver(error)) => Err(error.into()),
            Err(Raw::Panic(panic)) => std::panic::resume_unwind(panic),
        }
    }

    /// The boundary a use case declares at the end of its pipe. Keeps the body's channels, turns
    /// a panic and `TransactionFailed` into defects, and surfaces `PersistenceUnavailable` as the
    /// body's own failure.
    pub async fn with_unit_of_work<T, E, F>(&self, body: F) -> Result<T, Failure<E>>
    where
        F: Future<Output = Result<T, Failure<E>>> + Send,
        T: Send,
        E: From<PersistenceUnavailable> + Send,
    {
        match self.run_raw(body).await {
            Ok(value) => Ok(value),
            Err(Raw::Body(failure)) => Err(failure),
            Err(Raw::Panic(panic)) => Err(Failure::Defect(Defect::from_panic(panic))),
            Err(Raw::Driver(DriverError::TransactionFailed(failed))) => {
                Err(Failure::Defect(Defect::new(failed)))
            }
            Err(Raw::Driver(DriverError::PersistenceUnavailable(unavailable))) => {
                Err(Failure::Expected(E::from(unavailable)))
            }
        }
    }

    async fn run_raw<T, E, F>(&self, body: F) -> Result<T, Raw<E>>
    where
        F: Future<Output = Result<T, E>> + Send,
        T: Send,
        E: Send,
    {
        match SCOPE.try_with(Arc::clone) {
            Ok(scope) => run_nested(scope, body).await,
            Err(_) => self.run_outermost(body).await,
        }
    }

    async fn run_outermost<T, E, F>(&self, body: F) -> Result<T, Raw<E>>
    where
        F: Future<Output = Result<T, E>> + Send,
        T: Send,
        E: Send,
    {
        let driver = Arc::clone(&self.inner.driver);
        let handle = driver.begin().await.map_err(Raw::Driver)?;
        let scope = Arc::new(Scope {
            driver: Arc::clone(&driver),
            handle: Arc::clone(&handle),
            depth: AtomicUsize::new(0),
            deferred: Mutex::new(Vec::new()),
            abandoned: AtomicBool::new(false),
        });
        let mut guard = RollbackOnDrop {
            scope: Some(Arc::clone(&scope)),
        };
        let mut slot = None;
        let filled = &mut slot;
        let scoped = SCOPE.scope(Arc::clone(&scope), async move {
            *filled = Some(AssertUnwindSafe(body).catch_unwind().await);
        });
        driver.enter(&handle, Box::pin(scoped)).await;
        let Some(outcome) = slot else {
            rollback(&driver, &handle).await;
            guard.scope = None;
            return Err(Raw::Driver(
                TransactionFailed::new("the transaction driver did not run the unit of work")
                    .into(),
            ));
        };
        let result = match outcome {
            Ok(Ok(value)) if !scope.abandoned.load(Ordering::SeqCst) => {
                let committed = driver.commit(&handle).await;
                guard.scope = None;
                committed.map_err(Raw::Driver)?;
                Ok(value)
            }
            Ok(Ok(_)) => {
                rollback(&driver, &handle).await;
                guard.scope = None;
                Err(Raw::Driver(
                    TransactionFailed::new("a nested unit of work was abandoned mid-flight").into(),
                ))
            }
            Ok(Err(error)) => {
                rollback(&driver, &handle).await;
                guard.scope = None;
                Err(Raw::Body(error))
            }
            Err(panic) => {
                rollback(&driver, &handle).await;
                guard.scope = None;
                Err(Raw::Panic(panic))
            }
        };
        if result.is_ok() {
            let deferred = std::mem::take(&mut *scope.deferred());
            run_after_commit(deferred).await;
        }
        result
    }
}

async fn rollback(driver: &Arc<dyn ErasedDriver>, handle: &ErasedHandle) {
    if let Err(error) = driver.rollback(handle).await {
        tracing::error!(%error, "rolling back a unit of work failed");
    }
}

async fn run_nested<T, E, F>(scope: Arc<Scope>, body: F) -> Result<T, Raw<E>>
where
    F: Future<Output = Result<T, E>> + Send,
{
    let depth = scope.depth.fetch_add(1, Ordering::SeqCst) + 1;
    let leave = || scope.depth.fetch_sub(1, Ordering::SeqCst);
    if let Err(error) = scope.driver.savepoint(&scope.handle, depth).await {
        leave();
        return Err(Raw::Driver(error));
    }
    let buffered_on_entry = scope.deferred().len();
    let mut guard = AbandonOnDrop {
        scope: Some(Arc::clone(&scope)),
    };
    let outcome = AssertUnwindSafe(body).catch_unwind().await;
    guard.scope = None;
    let result = match outcome {
        Ok(Ok(value)) => scope
            .driver
            .release_savepoint(&scope.handle, depth)
            .await
            .map(|()| value)
            .map_err(Raw::Driver),
        Ok(Err(error)) => {
            undo_savepoint(&scope, depth, buffered_on_entry).await;
            Err(Raw::Body(error))
        }
        Err(panic) => {
            undo_savepoint(&scope, depth, buffered_on_entry).await;
            Err(Raw::Panic(panic))
        }
    };
    leave();
    result
}

async fn undo_savepoint(scope: &Scope, depth: usize, buffered_on_entry: usize) {
    scope.deferred().truncate(buffered_on_entry);
    if let Err(error) = scope
        .driver
        .rollback_to_savepoint(&scope.handle, depth)
        .await
    {
        scope.abandoned.store(true, Ordering::SeqCst);
        tracing::error!(%error, "rolling back to a savepoint failed");
    }
}

/// The work is already durable, so a caller that goes away must not take its reactions with it:
/// they run on a task of their own, which also puts them outside the committed scope.
#[cfg(not(target_arch = "wasm32"))]
async fn run_after_commit(deferred: Vec<Deferred>) {
    if deferred.is_empty() {
        return;
    }
    let drained = tokio::spawn(async move {
        for drain in deferred {
            drain().await;
        }
    });
    if let Err(error) = drained.await {
        tracing::error!(%error, "running after-commit reactions failed");
    }
}

/// A Worker has no runtime to spawn on, and workerd never cancels an invocation's future when
/// its caller hangs up, so the reactions run inline, still outside the committed scope.
#[cfg(target_arch = "wasm32")]
async fn run_after_commit(deferred: Vec<Deferred>) {
    for drain in deferred {
        drain().await;
    }
}

fn run_error_defect(error: RunError<Defect>) -> Defect {
    match error {
        RunError::Body(defect) => defect,
        RunError::TransactionFailed(failed) => Defect::new(failed),
        RunError::PersistenceUnavailable(unavailable) => Defect::new(unavailable),
    }
}

impl UnitOfWork {
    /// Each deferred reaction in a unit of work of its own.
    pub(crate) fn reaction_boundary(&self) -> ReactionBoundary {
        let unit_of_work = self.clone();
        Arc::new(move |reaction: Reaction| {
            let unit_of_work = unit_of_work.clone();
            Box::pin(async move { unit_of_work.run(reaction).await.map_err(run_error_defect) })
        })
    }

    pub(crate) async fn run_reaction<T: Send>(
        &self,
        body: impl Future<Output = Result<T, Defect>> + Send,
    ) -> Result<T, Defect> {
        self.run(body).await.map_err(run_error_defect)
    }
}

struct Sink {
    unit_of_work: UnitOfWork,
}

impl DeferralSink for Sink {
    fn defer<'a>(
        &'a self,
        bus: &'a EventBus,
        events: &'a [AnyEvent],
    ) -> BoxFuture<'a, EventResult> {
        Box::pin(async move {
            let Ok(scope) = SCOPE.try_with(Arc::clone) else {
                return Err(Defect::new(EventDispatchedOutsideUnitOfWork {
                    tags: events.iter().map(|event| event.tag().to_owned()).collect(),
                }));
            };
            let bus = bus.clone();
            let events = events.to_vec();
            let after_commit: Deferred = match &self.unit_of_work.inner.mode {
                Mode::InProcess => {
                    let boundary = self.unit_of_work.reaction_boundary();
                    Box::new(move || {
                        Box::pin(async move { bus.drain(&events, Some(&boundary)).await })
                    })
                }
                Mode::Durable(transport) => {
                    let envelopes = bus.envelop(&events)?;
                    if envelopes.is_empty() {
                        Box::new(move || Box::pin(async move { bus.broadcast(&events) }))
                    } else {
                        transport.enqueue(&envelopes).await?;
                        let transport = Arc::clone(transport);
                        Box::new(move || {
                            Box::pin(async move {
                                if let Err(cause) = transport.flush(&envelopes).await {
                                    bus.report_unhandled(UnhandledFailure {
                                        source: "DurableTransport".to_owned(),
                                        kind: UnhandledFailureKind::AfterCommitFlush,
                                        event_tag: None,
                                        cause,
                                    });
                                }
                                bus.broadcast(&events);
                            })
                        })
                    }
                }
            };
            scope.deferred().push(after_commit);
            Ok(())
        })
    }
}

/// `.with_unit_of_work(&uow)` at the end of a use case's future.
pub trait WithUnitOfWork<T, E>: Future<Output = Result<T, Failure<E>>> + Send + Sized {
    fn with_unit_of_work(
        self,
        unit_of_work: &UnitOfWork,
    ) -> impl Future<Output = Result<T, Failure<E>>> + Send
    where
        T: Send,
        E: From<PersistenceUnavailable> + Send,
    {
        let unit_of_work = unit_of_work.clone();
        async move { unit_of_work.with_unit_of_work(self).await }
    }
}

impl<T, E, F> WithUnitOfWork<T, E> for F where F: Future<Output = Result<T, Failure<E>>> + Send {}

/// Free-function form of [`UnitOfWork::with_unit_of_work`].
pub async fn with_unit_of_work<T, E, F>(unit_of_work: &UnitOfWork, body: F) -> Result<T, Failure<E>>
where
    F: Future<Output = Result<T, Failure<E>>> + Send,
    T: Send,
    E: From<PersistenceUnavailable> + Send,
{
    unit_of_work.with_unit_of_work(body).await
}
