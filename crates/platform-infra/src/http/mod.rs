//! What endpoints are written on: the contracts' wire rules as axum responses and extractors,
//! the per-route span and declared-error check, and the router's 404s. See `README.md`.

mod extract;
mod failure;
mod router;
mod success;

pub use extract::{Path, Payload, Query};
pub use failure::{HttpFailure, IntoHttpFailure, recover_persistence_unavailable};
pub use router::{UnknownEndpoint, api_router, axum_path, endpoint, route};
pub use success::{ApiJson, EmptyBody};

#[cfg(test)]
mod example_endpoint_test;
#[cfg(test)]
mod failure_test;
