#![forbid(unsafe_code)]
//! Everything the billing module takes from its peers: whether a caller belongs to (and
//! administers) an organization, and whether they are a super-admin. Only
//! `infrastructure/src/acl` names these.

pub use organization_exports::organization_access_queries;
pub use role_exports::role_access_queries;
