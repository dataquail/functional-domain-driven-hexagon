use auth_domain::api_token::id::ApiTokenId;
use cqrs::{Message, NoFailure, Write};
use serde::{Deserialize, Serialize};

/// The last-used stamp the authentication middleware fires after every bearer lookup. No sliding
/// expiry, and no failure channel: the stamp must never fail a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TouchApiTokenCommand {
    pub api_token_id: ApiTokenId,
    pub threshold_seconds: i64,
}

impl Message for TouchApiTokenCommand {
    type Side = Write;
    const TAG: &'static str = "TouchApiTokenCommand";
    type Success = ();
    type Failure = NoFailure;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use auth_domain::api_token::id::ApiTokenId;
    use cqrs::testing::Sample;
    use uuid::Uuid;

    use super::TouchApiTokenCommand;

    impl Sample for TouchApiTokenCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                api_token_id: ApiTokenId::new(Uuid::from_u128(1)),
                threshold_seconds: 60,
            }]
        }
    }
}
