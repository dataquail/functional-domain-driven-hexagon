#![forbid(unsafe_code)]
//! The Rust mirror of `packages/contracts`: the HTTP wire of `DomainApi` and `CliApi`.

pub mod datetime;
pub mod decode;
pub mod endpoints;
pub mod error;
pub mod http_errors;
pub mod ids;
pub mod js;

pub mod auth;
pub mod auth_device;
pub mod auth_session;
pub mod auth_tokens;
pub mod billing;
pub mod billing_webhooks;
pub mod cli_auth;
pub mod cli_organization;
pub mod cli_todos;
pub mod invitations;
pub mod organization;
pub mod organization_admin;
pub mod todos;
pub mod user;

pub use datetime::DateTimeUtc;
pub use decode::{DecodeFailure, DecodeKind, PathParams, Validate};
pub use error::{ApiError, TaggedApiError};
