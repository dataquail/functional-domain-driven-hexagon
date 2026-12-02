use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::mpsc;

use crate::defect::Defect;

/// Which isolated position the work was running in when it failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnhandledFailureKind {
    AfterCommitHandler,
    AfterCommitFlush,
    Saga,
}

impl UnhandledFailureKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AfterCommitHandler => "after-commit-handler",
            Self::AfterCommitFlush => "after-commit-flush",
            Self::Saga => "saga",
        }
    }
}

/// A failure no caller was left to receive: an after-commit reaction, a flush, or a saga.
#[derive(Debug, Clone)]
pub struct UnhandledFailure {
    pub source: String,
    pub kind: UnhandledFailureKind,
    pub event_tag: Option<String>,
    pub cause: Defect,
}

/// Where such failures go besides the log. Optional on the event bus.
pub trait UnhandledFailures: Send + Sync + 'static {
    fn report(&self, failure: UnhandledFailure);
}

/// Fans each reported failure out to every current subscriber; unbounded, so reporting never
/// blocks the position that is already failing.
#[derive(Default)]
pub struct BroadcastUnhandledFailures {
    subscribers: Mutex<Vec<mpsc::UnboundedSender<UnhandledFailure>>>,
}

impl BroadcastUnhandledFailures {
    pub fn new() -> Self {
        Self::default()
    }

    /// Only failures reported while subscribed arrive.
    pub fn subscribe(&self) -> mpsc::UnboundedReceiver<UnhandledFailure> {
        let (sender, receiver) = mpsc::unbounded_channel();
        self.subscribers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(sender);
        receiver
    }
}

impl UnhandledFailures for BroadcastUnhandledFailures {
    fn report(&self, failure: UnhandledFailure) {
        self.subscribers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|subscriber| subscriber.send(failure.clone()).is_ok());
    }
}

pub fn make_unhandled_failures() -> Arc<BroadcastUnhandledFailures> {
    Arc::new(BroadcastUnhandledFailures::new())
}
