#![forbid(unsafe_code)]
//! The test composition root (= server `test-utils`): the test database, the test server built
//! from the production module graph, its in-memory HTTP client, and the shared fakes. See
//! `README.md`.

pub mod client;
pub mod fakes;
pub mod integration;
pub mod server;

#[cfg(test)]
mod client_test;
#[cfg(test)]
mod outbox_integration_test;
