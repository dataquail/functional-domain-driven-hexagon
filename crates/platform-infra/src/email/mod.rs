//! Outbound email transports behind `kernel::ports::Mailer`; `MAILER` picks one.

mod cloudflare_email_mailer;
mod daily_capped_mailer;
mod log_mailer;
mod mailer_live;
mod mailpit_mailer;

pub use cloudflare_email_mailer::CloudflareEmailMailer;
pub use daily_capped_mailer::DailyCappedMailer;
pub use kernel::ports::{MailDeliveryError, MailMessage, Mailer};
pub use log_mailer::LogMailer;
pub use mailer_live::{MailerReach, MailerSelectionError, mailer_live};
pub use mailpit_mailer::MailpitMailer;

#[cfg(test)]
mod cloudflare_email_mailer_test;
#[cfg(test)]
mod daily_capped_mailer_integration_test;
#[cfg(test)]
mod log_mailer_test;
#[cfg(test)]
mod mailer_live_test;
#[cfg(test)]
mod mailpit_mailer_test;
