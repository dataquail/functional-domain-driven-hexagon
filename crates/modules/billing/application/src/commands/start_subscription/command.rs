use billing_domain::subscription::errors::{
    BillingGatewayUnavailable, InsertSubscriptionError, SubscriptionAlreadyExistsForOrganization,
};
use billing_domain::subscription::root::SubscriptionRoot;
use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use serde::{Deserialize, Serialize};

/// Subscribes an organization: a customer and a subscription at the provider, then the local
/// aggregate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartSubscriptionCommand {
    pub organization_id: OrganizationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StartedSubscription(pub SubscriptionRoot);

impl Message for StartSubscriptionCommand {
    type Side = Write;
    const TAG: &'static str = "StartSubscriptionCommand";
    type Success = StartedSubscription;
    type Failure = StartSubscriptionError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum StartSubscriptionError {
    #[error(transparent)]
    SubscriptionAlreadyExistsForOrganization(SubscriptionAlreadyExistsForOrganization),
    #[error(transparent)]
    BillingGatewayUnavailable(BillingGatewayUnavailable),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<SubscriptionAlreadyExistsForOrganization> for StartSubscriptionError {
    fn from(error: SubscriptionAlreadyExistsForOrganization) -> Self {
        Self::SubscriptionAlreadyExistsForOrganization(error)
    }
}

impl From<BillingGatewayUnavailable> for StartSubscriptionError {
    fn from(error: BillingGatewayUnavailable) -> Self {
        Self::BillingGatewayUnavailable(error)
    }
}

impl From<PersistenceUnavailable> for StartSubscriptionError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

impl From<InsertSubscriptionError> for StartSubscriptionError {
    fn from(error: InsertSubscriptionError) -> Self {
        match error {
            InsertSubscriptionError::SubscriptionAlreadyExistsForOrganization(inner) => {
                Self::SubscriptionAlreadyExistsForOrganization(inner)
            }
            InsertSubscriptionError::PersistenceUnavailable(inner) => {
                Self::PersistenceUnavailable(inner)
            }
        }
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use billing_domain::subscription::errors::{
        BillingGatewayUnavailable, SubscriptionAlreadyExistsForOrganization,
    };
    use billing_domain::subscription::id::SubscriptionId;
    use billing_domain::subscription::root::SubscriptionRoot;
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, PersistenceUnavailable};
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::{StartSubscriptionCommand, StartSubscriptionError, StartedSubscription};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));

    impl Sample for StartSubscriptionCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: ORGANIZATION,
            }]
        }
    }

    impl Sample for StartedSubscription {
        fn samples() -> Vec<Self> {
            let subscription = SubscriptionRoot {
                id: SubscriptionId::new(Uuid::from_u128(3)),
                organization_id: ORGANIZATION,
                stripe_customer_id: "cus_1".to_owned(),
                stripe_subscription_id: "sub_1".to_owned(),
                status: "active".to_owned(),
                current_period_end: None,
                created_at: OffsetDateTime::UNIX_EPOCH,
                updated_at: OffsetDateTime::UNIX_EPOCH,
            };
            vec![
                Self(subscription.clone()),
                Self(SubscriptionRoot {
                    current_period_end: Some(OffsetDateTime::UNIX_EPOCH),
                    ..subscription
                }),
            ]
        }
    }

    impl Sample for StartSubscriptionError {
        fn samples() -> Vec<Self> {
            vec![
                SubscriptionAlreadyExistsForOrganization {
                    organization_id: ORGANIZATION,
                }
                .into(),
                BillingGatewayUnavailable {
                    message: "stripe is down".to_owned(),
                }
                .into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
