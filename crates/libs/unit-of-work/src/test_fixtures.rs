use std::sync::{Arc, Mutex};

use cqrs::{AnyEvent, Event, Failure};
use serde::{Deserialize, Serialize};

use crate::errors::PersistenceUnavailable;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "Buffered")]
pub struct Buffered {
    pub value: String,
}

impl Event for Buffered {
    const TAG: &'static str = "Buffered";
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "Unwatched")]
pub struct Unwatched {
    pub value: String,
}

impl Event for Unwatched {
    const TAG: &'static str = "Unwatched";
}

pub fn buffered(value: &str) -> AnyEvent {
    Buffered {
        value: value.to_owned(),
    }
    .into()
}

pub fn unwatched(value: &str) -> AnyEvent {
    Unwatched {
        value: value.to_owned(),
    }
    .into()
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum UseCaseError {
    #[error("rejected")]
    Rejected,
    #[error(transparent)]
    Unavailable(#[from] PersistenceUnavailable),
}

pub type UseCaseResult<T> = Result<T, Failure<UseCaseError>>;

pub type Log = Arc<Mutex<Vec<String>>>;

pub fn note(log: &Log, entry: impl Into<String>) {
    log.lock().expect("log").push(entry.into());
}

pub fn entries(log: &Log) -> Vec<String> {
    log.lock().expect("log").clone()
}

/// Subscribes an after-commit handler that notes each value it sees.
pub fn note_after_commit(bus: &cqrs::EventBus, name: &str, log: &Log) {
    let log = Arc::clone(log);
    bus.subscribe_after_commit(name, move |event: Buffered| {
        let log = Arc::clone(&log);
        async move {
            note(&log, event.value);
            Ok(())
        }
    })
    .expect("subscribed");
}
