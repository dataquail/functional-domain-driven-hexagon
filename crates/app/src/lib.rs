#![forbid(unsafe_code)]
//! The composition of every module (= `application-modules.ts` + the shared `cqrs-runtime.ts`
//! slice): the runtime, each module once, the buses over their tables, the policy registry and
//! the router. See `README.md`.

mod application;
mod authentication;
mod memo;
mod modules;
mod state;

pub use application::{
    Application, ApplicationAdapters, ApplicationEnvironment, AssemblyError, Authentication,
    build_application,
};
pub use state::AppState;

#[cfg(test)]
mod application_test;
#[cfg(test)]
mod authentication_integration_test;
#[cfg(test)]
mod memo_test;
