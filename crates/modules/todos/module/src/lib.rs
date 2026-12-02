#![forbid(unsafe_code)]
//! The todos module's wiring plane (= `todos.module.ts`).

pub mod command_handlers;
pub mod module;
pub mod platform;
pub mod query_handlers;

#[cfg(test)]
mod command_handlers_test;
#[cfg(test)]
mod query_handlers_test;
