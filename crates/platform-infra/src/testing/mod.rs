//! Test stand-ins for the platform's seams, behind the `testing` feature.

mod fake_authenticator;

pub use fake_authenticator::{FakeAuthenticator, MEMBER_CALLER_ID, SUPER_ADMIN_CALLER_ID};
pub use kernel::testing::{CryptoFake, FixedClock, MailerFake};
