//! The shared test doubles, in one place: the platform's seams, the recording buses and the
//! pass-through unit of work. A fake only one module's tests need lives in that module.

pub use cqrs::testing::{RecordingCommandBus, RecordingEventBus, RecordingQueryBus};
pub use platform_infra::testing::{
    CryptoFake, FakeAuthenticator, FixedClock, MEMBER_CALLER_ID, MailerFake, SUPER_ADMIN_CALLER_ID,
};
pub use unit_of_work::testing::PassThroughUnitOfWork;

use async_trait::async_trait;
use axum::http::{Request, Response};
use platform_infra::runtime::{IssuerTransport, IssuerTransportError};

/// An identity issuer no test reaches: every request answers as unreachable.
pub struct UnreachableIssuer;

#[async_trait]
impl IssuerTransport for UnreachableIssuer {
    async fn fetch(
        &self,
        _request: Request<Vec<u8>>,
    ) -> Result<Response<Vec<u8>>, IssuerTransportError> {
        Err(IssuerTransportError {
            message: "no identity issuer in tests".to_owned(),
        })
    }
}
