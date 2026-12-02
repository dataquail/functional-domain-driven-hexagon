#![forbid(unsafe_code)]
//! Cron jobs over the database, run by the Worker's `scheduled` handler.

mod purge_expired_sessions;

pub use purge_expired_sessions::{PurgeResult, purge_expired_sessions};

#[cfg(test)]
mod purge_expired_sessions_integration_test;
