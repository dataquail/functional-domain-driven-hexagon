use billing_domain::subscription::errors::{BillingGatewayUnavailable, SubscriptionNotFound};
use billing_domain::subscription::root::SubscriptionRoot;
use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use serde::{Deserialize, Serialize};

/// Cancels an organization's subscription at the provider, then locally.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelSubscriptionCommand {
    pub organization_id: OrganizationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CanceledSubscription(pub SubscriptionRoot);

impl Message for CancelSubscriptionCommand {
    type Side = Write;
    const TAG: &'static str = "CancelSubscriptionCommand";
    type Success = CanceledSubscription;
    type Failure = CancelSubscriptionError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum CancelSubscriptionError {
    #[error(transparent)]
    SubscriptionNotFound(SubscriptionNotFound),
    #[error(transparent)]
    BillingGatewayUnavailable(BillingGatewayUnavailable),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<SubscriptionNotFound> for CancelSubscriptionError {
    fn from(error: SubscriptionNotFound) -> Self {
        Self::SubscriptionNotFound(error)
    }
}

impl From<BillingGatewayUnavailable> for CancelSubscriptionError {
    fn from(error: BillingGatewayUnavailable) -> Self {
        Self::BillingGatewayUnavailable(error)
    }
}

impl From<PersistenceUnavailable> for CancelSubscriptionError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use billing_domain::subscription::errors::{BillingGatewayUnavailable, SubscriptionNotFound};
    use billing_domain::subscription::id::SubscriptionId;
    use billing_domain::subscription::root::SubscriptionRoot;
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, PersistenceUnavailable};
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::{CancelSubscriptionCommand, CancelSubscriptionError, CanceledSubscription};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));

    impl Sample for CancelSubscriptionCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: ORGANIZATION,
            }]
        }
    }

    impl Sample for CanceledSubscription {
        fn samples() -> Vec<Self> {
            vec![Self(SubscriptionRoot {
                id: SubscriptionId::new(Uuid::from_u128(3)),
                organization_id: ORGANIZATION,
                stripe_customer_id: "cus_1".to_owned(),
                stripe_subscription_id: "sub_1".to_owned(),
                status: "canceled".to_owned(),
                current_period_end: Some(OffsetDateTime::UNIX_EPOCH),
                created_at: OffsetDateTime::UNIX_EPOCH,
                updated_at: OffsetDateTime::UNIX_EPOCH,
            })]
        }
    }

    impl Sample for CancelSubscriptionError {
        fn samples() -> Vec<Self> {
            vec![
                SubscriptionNotFound {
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
