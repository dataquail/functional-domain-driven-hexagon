use cqrs::{Message, Write};
use kernel::ddd::PersistenceUnavailable;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Brings the local subscription in step with a provider-reported status. The webhook adapter
/// translates Stripe's vocabulary into these fields, so the command carries no Stripe types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncSubscriptionCommand {
    pub stripe_subscription_id: String,
    pub status: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub current_period_end: Option<OffsetDateTime>,
}

impl Message for SyncSubscriptionCommand {
    type Side = Write;
    const TAG: &'static str = "SyncSubscriptionCommand";
    type Success = ();
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use time::OffsetDateTime;

    use super::SyncSubscriptionCommand;

    impl Sample for SyncSubscriptionCommand {
        fn samples() -> Vec<Self> {
            vec![
                Self {
                    stripe_subscription_id: "sub_1".to_owned(),
                    status: "active".to_owned(),
                    current_period_end: Some(OffsetDateTime::UNIX_EPOCH),
                },
                Self {
                    stripe_subscription_id: "sub_1".to_owned(),
                    status: "canceled".to_owned(),
                    current_period_end: None,
                },
            ]
        }
    }
}
