#![forbid(unsafe_code)]
//! The user module's wiring plane (= `user.module.ts`).

pub mod command_handlers;
pub mod event_span_attributes;
pub mod module;
pub mod platform;
pub mod query_handlers;

#[cfg(test)]
mod command_handlers_test;
#[cfg(test)]
mod query_handlers_test;
