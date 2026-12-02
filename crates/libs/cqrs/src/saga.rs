use std::future::Future;
use std::panic::AssertUnwindSafe;

use futures::FutureExt;
use futures::future::BoxFuture;
use tokio::task::JoinHandle;
use tracing::Instrument;

use crate::defect::Defect;
use crate::event_bus::{EventBus, EventStream};
use crate::unhandled_failures::{UnhandledFailure, UnhandledFailureKind};

type Run = Box<dyn FnOnce(EventStream) -> BoxFuture<'static, ()> + Send>;

/// A process manager over post-commit events: it correlates several events over time and
/// compensates when a later step fails. It cannot fail — compensation is its own job — so a
/// saga that panics is reported and takes only itself down.
///
/// In-memory and lossy across a restart; it runs on its own task, so it never inherits a
/// publisher's unit of work.
pub struct Saga {
    name: String,
    tags: Vec<&'static str>,
    run: Run,
}

impl Saga {
    pub fn new<F, Fut>(name: impl Into<String>, tags: &[&'static str], run: F) -> Self
    where
        F: FnOnce(EventStream) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        Self {
            name: name.into(),
            tags: tags.to_vec(),
            run: Box::new(move |events| Box::pin(run(events))),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn tags(&self) -> &[&'static str] {
        &self.tags
    }
}

/// Runs sagas until shut down (or dropped). Each is subscribed before `start` returns, so none
/// misses an event published right after boot. Shutting down is not reported as a failure.
pub struct SagaRunner {
    tasks: Vec<JoinHandle<()>>,
}

impl SagaRunner {
    pub fn start(bus: &EventBus, sagas: Vec<Saga>) -> Self {
        let tasks = sagas
            .into_iter()
            .map(|saga| {
                let events = bus.stream(&saga.tags);
                let bus = bus.clone();
                let span = tracing::info_span!("saga", otel.name = %format!("saga.{}", saga.name));
                let Saga { name, run, .. } = saga;
                tokio::spawn(
                    async move {
                        if let Err(panic) = AssertUnwindSafe(run(events)).catch_unwind().await {
                            bus.report_unhandled(UnhandledFailure {
                                source: name,
                                kind: UnhandledFailureKind::Saga,
                                event_tag: None,
                                cause: Defect::from_panic(panic),
                            });
                        }
                    }
                    .instrument(span),
                )
            })
            .collect();
        Self { tasks }
    }

    pub fn shutdown(self) {
        drop(self);
    }
}

impl Drop for SagaRunner {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}
