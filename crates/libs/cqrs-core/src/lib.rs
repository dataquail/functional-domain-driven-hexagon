#![forbid(unsafe_code)]
//! The runtime-free half of `cqrs`: the `Event` trait a domain crate implements and the
//! `Failure` / `Defect` channel its ports return. `cqrs` re-exports them unchanged; see `README.md`.

mod defect;

pub use defect::{Defect, DefectMessage, Failure, HandlerPanicked};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// A domain event: plain data with the tag a bus routes on. Encode the tag into the payload
/// (`#[serde(tag = "_tag", rename = "…")]`) to keep the wire shape the TS events had.
pub trait Event: Serialize + DeserializeOwned + Clone + Send + Sync + 'static {
    const TAG: &'static str;
}
