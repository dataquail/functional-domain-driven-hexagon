#![forbid(unsafe_code)]
//! The organization module's functional core: organizations, memberships, invitations and the
//! roles a member holds inside one organization.

pub mod domain_services;
pub mod invitation;
pub mod membership;
pub mod organization;
pub mod organization_roles;
pub mod ports;
