//! The domain-safe part: every item here is free of any runtime, so a domain crate may name it.

pub mod domain_event;
pub mod failure;
pub mod ids;
pub mod persistence_unavailable;
pub mod specification;

pub use domain_event::{DomainEvent, Event};
pub use failure::{Defect, DefectMessage, Failure};
pub use ids::{InvitationId, OrganizationId, UserId};
pub use persistence_unavailable::PersistenceUnavailable;
pub use specification::{Criteria, Field, Nullable, Scalar, ScalarValue, Spec, Specification};

#[cfg(test)]
mod ids_test;
#[cfg(test)]
mod specification_test;
