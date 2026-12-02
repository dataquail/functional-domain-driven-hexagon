#![forbid(unsafe_code)]
//! The organization module's use cases: organizations, memberships, invitations and
//! organization roles, the read models over them, and the policies that guard them.

pub mod commands;
pub mod policies;
pub mod queries;
