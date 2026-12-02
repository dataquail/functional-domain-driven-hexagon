#![forbid(unsafe_code)]
//! The role module's wiring plane (= `role.module.ts`). Role has no HTTP surface.

pub mod command_handlers;
pub mod event_span_attributes;
pub mod module;
pub mod platform;
pub mod query_handlers;

#[cfg(test)]
mod command_handlers_test;
#[cfg(test)]
mod query_handlers_test;
