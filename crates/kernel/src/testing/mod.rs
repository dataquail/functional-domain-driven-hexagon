//! Deterministic stand-ins for the clock and randomness ports, behind the `testing` feature.

mod crypto_fake;
mod fixed_clock;
#[cfg(feature = "application")]
mod mailer_fake;

pub use crypto_fake::CryptoFake;
pub use fixed_clock::FixedClock;
#[cfg(feature = "application")]
pub use mailer_fake::MailerFake;

#[cfg(test)]
mod crypto_fake_test;
#[cfg(test)]
mod fixed_clock_test;
#[cfg(test)]
#[cfg(feature = "application")]
mod mailer_fake_test;
