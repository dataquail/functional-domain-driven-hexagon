//! Outbound email transports behind `kernel::ports::Mailer`; `MAILER` picks one.

mod daily_capped_mailer;
mod log_mailer;
#[cfg(not(target_arch = "wasm32"))]
mod mailer_live;
#[cfg(not(target_arch = "wasm32"))]
mod mailpit_mailer;

pub use daily_capped_mailer::DailyCappedMailer;
pub use kernel::ports::{MailDeliveryError, MailMessage, Mailer};
pub use log_mailer::LogMailer;
#[cfg(not(target_arch = "wasm32"))]
pub use mailer_live::{MailerSelectionError, mailer_live};
#[cfg(not(target_arch = "wasm32"))]
pub use mailpit_mailer::MailpitMailer;

#[cfg(test)]
mod daily_capped_mailer_integration_test;
#[cfg(test)]
mod log_mailer_test;
#[cfg(test)]
mod mailer_live_test;
#[cfg(test)]
mod mailpit_mailer_test;
