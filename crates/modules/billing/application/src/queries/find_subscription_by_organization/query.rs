use billing_domain::subscription::id::SubscriptionId;
use cqrs::{Message, Read};
use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindSubscriptionByOrganizationQuery {
    pub organization_id: OrganizationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionView {
    pub id: SubscriptionId,
    pub organization_id: OrganizationId,
    pub status: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub current_period_end: Option<OffsetDateTime>,
}

impl Message for FindSubscriptionByOrganizationQuery {
    type Side = Read;
    const TAG: &'static str = "FindSubscriptionByOrganizationQuery";
    type Success = Option<SubscriptionView>;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use billing_domain::subscription::id::SubscriptionId;
    use cqrs::testing::Sample;
    use kernel::ddd::OrganizationId;
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::{FindSubscriptionByOrganizationQuery, SubscriptionView};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));

    impl Sample for FindSubscriptionByOrganizationQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: ORGANIZATION,
            }]
        }
    }

    impl Sample for SubscriptionView {
        fn samples() -> Vec<Self> {
            let view = Self {
                id: SubscriptionId::new(Uuid::from_u128(3)),
                organization_id: ORGANIZATION,
                status: "active".to_owned(),
                current_period_end: None,
            };
            vec![
                view.clone(),
                Self {
                    current_period_end: Some(OffsetDateTime::UNIX_EPOCH),
                    ..view
                },
            ]
        }
    }
}
