//! The slice of the composition root every root shares (`cqrs-runtime.ts`).

mod runtime;

pub use runtime::{CqrsRuntime, CqrsRuntimeOptions, EventQueue};

#[cfg(test)]
mod cqrs_runtime_test;
