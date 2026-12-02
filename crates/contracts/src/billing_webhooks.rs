//! `BillingContract.PublicGroup`: the `billingWebhooks` group, under `/webhooks`.
//!
//! `handleStripeWebhook` declares no payload, so the body is never decoded: the handler reads
//! the raw bytes for Stripe's signature check. Success is an empty `200`.
