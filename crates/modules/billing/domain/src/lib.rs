#![forbid(unsafe_code)]
//! The billing module's functional core: an organization's subscription and the Stripe webhook
//! deliveries that keep it in step with the provider.

pub mod ports;
pub mod subscription;
pub mod webhook_event;
