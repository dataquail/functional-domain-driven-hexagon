//! The application tier's ports. `clock` and `crypto` are domain-safe (pure traits); the event-bus
//! alias needs the `application` feature, which no domain crate enables.

pub mod actions;
#[cfg(feature = "application")]
pub mod authz;
pub mod clock;
pub mod crypto;
#[cfg(feature = "application")]
pub mod event_bus;
#[cfg(feature = "application")]
pub mod mailer;

pub use actions::Action;
#[cfg(feature = "application")]
pub use authz::{AppAuthz, CurrentUser, Forbidden, HasPermissions, ResourceNotFound};
pub use clock::Clock;
pub use crypto::Crypto;
#[cfg(feature = "application")]
pub use event_bus::DomainEventBus;
#[cfg(feature = "application")]
pub use mailer::{MailDeliveryError, MailMessage, Mailer};

#[cfg(test)]
mod actions_test;
#[cfg(test)]
#[cfg(feature = "application")]
mod authz_test;
