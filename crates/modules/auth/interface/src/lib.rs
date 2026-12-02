#![forbid(unsafe_code)]
//! The auth module's inbound adapters: the OIDC login/callback/logout, `GET /auth/me`, the API
//! token endpoints, the browser's device approval and the CLI's device start/token.

pub mod cli;
pub mod http;
