#![forbid(unsafe_code)]
//! The todos module's inbound adapters: the `todos` group under `/orgs/:orgId/todos` and the
//! CLI's `cliTodos` mirror under `/cli/orgs/:orgId/todos`.

pub mod cli;
pub mod http;
