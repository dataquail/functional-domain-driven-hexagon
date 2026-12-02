#![forbid(unsafe_code)]
//! The auth module's use cases: OIDC sign-in and sessions, personal API tokens, the CLI device
//! grant, and the read models the authentication middleware and `/auth/me` resolve.

pub mod commands;
pub mod queries;
