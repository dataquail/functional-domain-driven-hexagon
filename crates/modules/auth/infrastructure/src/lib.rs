#![forbid(unsafe_code)]
//! The auth module's driven adapters: the four `auth.*` repositories, the ACLs over the role and
//! user modules, and the OIDC relying-party client over the identity Worker.

pub mod acl;
pub mod clients;
pub mod repositories;
