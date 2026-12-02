#![forbid(unsafe_code)]
//! The billing module's driven adapters: its two repositories over the `billing` schema, the
//! ACLs to the organization and role modules, and the Stripe gateway.

pub mod acl;
pub mod clients;
pub mod repositories;
