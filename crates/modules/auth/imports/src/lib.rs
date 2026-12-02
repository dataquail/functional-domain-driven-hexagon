#![forbid(unsafe_code)]
//! Everything the auth module takes from other bounded contexts (= `auth.imports.ts`): whether a
//! caller is a platform super admin, and provisioning or finding a user by email at sign-in.

pub use role_exports::role_access_queries;
pub use user_exports::{user_access_commands, user_access_errors, user_sign_in_access_queries};
