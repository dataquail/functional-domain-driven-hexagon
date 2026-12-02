use auth_domain::session::id::SessionId;
use cqrs::{Message, NoFailure, Write};
use serde::{Deserialize, Serialize};

/// Dispatched by logout. Idempotent and unfailing: a missing or already-revoked session, or a
/// store outage, still lets the caller's cookie be cleared; the session's TTL ends it anyway.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokeSessionCommand {
    pub session_id: SessionId,
}

impl Message for RevokeSessionCommand {
    type Side = Write;
    const TAG: &'static str = "RevokeSessionCommand";
    type Success = ();
    type Failure = NoFailure;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use auth_domain::session::id::SessionId;
    use cqrs::testing::Sample;
    use uuid::Uuid;

    use super::RevokeSessionCommand;

    impl Sample for RevokeSessionCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                session_id: SessionId::new(Uuid::from_u128(1)),
            }]
        }
    }
}
