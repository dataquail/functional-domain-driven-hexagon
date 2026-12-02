#![forbid(unsafe_code)]
//! The billing module's use cases: starting, canceling and syncing an organization's
//! subscription, ingesting Stripe webhooks, the read model over the subscription, and the
//! policies that guard it.

pub mod commands;
pub mod policies;
pub mod queries;
