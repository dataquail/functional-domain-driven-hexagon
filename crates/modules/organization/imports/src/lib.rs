#![forbid(unsafe_code)]
//! Everything the organization module takes from its peers: whether a caller is a super-admin
//! (role) and members' emails (user). Only `infrastructure/src/acl` names these.

pub use role_exports::role_access_queries;
pub use user_exports::user_access_queries;
