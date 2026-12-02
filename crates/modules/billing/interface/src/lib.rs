#![forbid(unsafe_code)]
//! The billing module's inbound adapters: the `billing` group under `/orgs/:orgId/billing`, the
//! public `billingWebhooks` group Stripe posts to, and the reaction that syncs a subscription
//! from an ingested Stripe event.

pub mod events;
pub mod http;
