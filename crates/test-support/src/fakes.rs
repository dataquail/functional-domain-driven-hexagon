//! The shared test doubles, in one place: the platform's seams, the recording buses and the
//! pass-through unit of work. A fake only one module's tests need lives in that module.

pub use cqrs::testing::{RecordingCommandBus, RecordingEventBus, RecordingQueryBus};
pub use platform_infra::testing::{
    CryptoFake, FakeAuthenticator, FixedClock, MEMBER_CALLER_ID, MailerFake, SUPER_ADMIN_CALLER_ID,
};
pub use unit_of_work::testing::PassThroughUnitOfWork;
