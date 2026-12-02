#![forbid(unsafe_code)]
//! The runtime-free half of `unit-of-work`: `PersistenceUnavailable`, the transient-store signal
//! every repository port's error channel includes. `unit-of-work` re-exports it unchanged.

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
