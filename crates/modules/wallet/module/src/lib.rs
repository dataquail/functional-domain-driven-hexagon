#![forbid(unsafe_code)]
//! The wallet module's wiring plane (= `wallet.module.ts`).

pub mod command_handlers;
pub mod event_span_attributes;
pub mod module;
pub mod platform;

#[cfg(test)]
mod command_handlers_test;
