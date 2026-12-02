use serde::{Deserialize, Serialize};

/// The store backing a repository is momentarily unable to serve the request. The one
/// persistence failure a use case has to think about: transports turn it into a 503.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct PersistenceUnavailable {
    pub message: String,
}

impl PersistenceUnavailable {
    pub const TAG: &'static str = "PersistenceUnavailable";

    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// The boundary's own machinery failed (a rejected commit, an unreleasable savepoint). No use
/// case can act on it, so `with_unit_of_work` demotes it to a defect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct TransactionFailed {
    pub message: String,
}

impl TransactionFailed {
    pub const TAG: &'static str = "TransactionFailed";

    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// What a [`TransactionDriver`](crate::TransactionDriver) reports.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DriverError {
    #[error(transparent)]
    TransactionFailed(#[from] TransactionFailed),
    #[error(transparent)]
    PersistenceUnavailable(#[from] PersistenceUnavailable),
}

/// How [`UnitOfWork::run`](crate::UnitOfWork::run) fails: the body's own error, or the boundary's.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RunError<E> {
    #[error("{0}")]
    Body(E),
    #[error(transparent)]
    TransactionFailed(TransactionFailed),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl<E> From<DriverError> for RunError<E> {
    fn from(error: DriverError) -> Self {
        match error {
            DriverError::TransactionFailed(failed) => Self::TransactionFailed(failed),
            DriverError::PersistenceUnavailable(unavailable) => {
                Self::PersistenceUnavailable(unavailable)
            }
        }
    }
}

/// An event was dispatched with no unit of work open — almost always a forgotten boundary.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "EventBus.dispatch requires a unit of work: none is open when dispatching {} (did you forget with_unit_of_work?)",
    .tags.iter().map(|tag| format!("'{tag}'")).collect::<Vec<_>>().join(", ")
)]
pub struct EventDispatchedOutsideUnitOfWork {
    pub tags: Vec<String>,
}
