use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};

#[cfg(target_arch = "wasm32")]
use futures::future::BoxFuture;
#[cfg(not(target_arch = "wasm32"))]
use tokio::task::JoinSet;
use tracing::Instrument;

/// Background work a request schedules but does not wait for (a session's sliding-TTL touch).
/// Every task is tracked, so a test, or a shutdown, can wait for all of them with `drain`.
#[derive(Clone, Default)]
pub struct ExecutionContext {
    #[cfg(not(target_arch = "wasm32"))]
    tasks: Arc<Mutex<JoinSet<()>>>,
    #[cfg(target_arch = "wasm32")]
    tasks: Arc<Mutex<Vec<BoxFuture<'static, ()>>>>,
}

impl ExecutionContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// Spawns `work` on the current runtime, inside the caller's span.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait_until(&self, work: impl Future<Output = ()> + Send + 'static) {
        self.tasks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .spawn(work.in_current_span());
    }

    /// A Worker has no runtime to spawn on: the work waits for `drain`, which the platform hands
    /// to the invocation's `waitUntil`.
    #[cfg(target_arch = "wasm32")]
    pub fn wait_until(&self, work: impl Future<Output = ()> + Send + 'static) {
        self.tasks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Box::pin(work.in_current_span()));
    }

    /// Waits for every task spawned so far, and for any those tasks spawn in turn.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn drain(&self) {
        loop {
            let mut pending =
                std::mem::take(&mut *self.tasks.lock().unwrap_or_else(PoisonError::into_inner));
            if pending.is_empty() {
                return;
            }
            while let Some(joined) = pending.join_next().await {
                if let Err(error) = joined {
                    tracing::error!(%error, "background work failed");
                }
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn drain(&self) {
        loop {
            let pending =
                std::mem::take(&mut *self.tasks.lock().unwrap_or_else(PoisonError::into_inner));
            if pending.is_empty() {
                return;
            }
            futures::future::join_all(pending).await;
        }
    }
}
