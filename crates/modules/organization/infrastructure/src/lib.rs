#![forbid(unsafe_code)]
//! The organization module's driven adapters: its four repositories over the `"organization"`
//! schema, the ACLs to the role and user modules, and the invitation mailer.

pub mod acl;
pub mod clients;
pub mod repositories;
