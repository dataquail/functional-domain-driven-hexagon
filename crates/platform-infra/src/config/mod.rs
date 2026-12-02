//! The server's environment, read once at the composition root.

mod env_vars;
mod redacted;

pub use env_vars::{Config, ConfigError, ConfigProblem, MailerKind};
pub use redacted::Redacted;

#[cfg(test)]
pub(crate) mod env_vars_test;
