use auth_domain::session::id::SessionId;
use cqrs::{Message, NoFailure, Write};
use serde::{Deserialize, Serialize};

/// The sliding-TTL refresh the authentication middleware fires after every session lookup. The
/// handler throttles and swallows its own failures, so a refresh never fails a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TouchSessionCommand {
    pub session_id: SessionId,
    pub ttl_seconds: i64,
    pub threshold_seconds: i64,
}

impl Message for TouchSessionCommand {
    type Side = Write;
    const TAG: &'static str = "TouchSessionCommand";
    type Success = ();
    type Failure = NoFailure;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use auth_domain::session::id::SessionId;
    use cqrs::testing::Sample;
    use uuid::Uuid;

    use super::TouchSessionCommand;

    impl Sample for TouchSessionCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                session_id: SessionId::new(Uuid::from_u128(1)),
                ttl_seconds: 3600,
                threshold_seconds: 60,
            }]
        }
    }
}
