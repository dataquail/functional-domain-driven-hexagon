#![forbid(unsafe_code)]
//! The server's shared infrastructure (`globals/infrastructure`). See `README.md`.

pub mod auth;
pub mod config;
pub mod database;
pub mod events;

pub mod cqrs_runtime;
pub mod http;
#[cfg(test)]
mod test_fixtures;

pub mod email;
#[cfg(not(target_arch = "wasm32"))]
pub mod observability;
pub mod runtime;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
