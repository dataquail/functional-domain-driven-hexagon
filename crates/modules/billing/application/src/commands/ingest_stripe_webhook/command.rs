use billing_domain::subscription::errors::InvalidWebhookSignature;
use cqrs::{Message, Write};
use kernel::ddd::PersistenceUnavailable;
use serde::{Deserialize, Serialize};

/// One Stripe delivery: `payload` is the exact body Stripe signed and `signature` its
/// `stripe-signature` header. Neither reaches a span: the body is unbounded, the header a
/// credential.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestStripeWebhookCommand {
    pub payload: String,
    pub signature: String,
}

impl Message for IngestStripeWebhookCommand {
    type Side = Write;
    const TAG: &'static str = "IngestStripeWebhookCommand";
    type Success = ();
    type Failure = IngestStripeWebhookError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum IngestStripeWebhookError {
    #[error(transparent)]
    InvalidWebhookSignature(InvalidWebhookSignature),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<InvalidWebhookSignature> for IngestStripeWebhookError {
    fn from(error: InvalidWebhookSignature) -> Self {
        Self::InvalidWebhookSignature(error)
    }
}

impl From<PersistenceUnavailable> for IngestStripeWebhookError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use billing_domain::subscription::errors::InvalidWebhookSignature;
    use cqrs::testing::Sample;
    use kernel::ddd::PersistenceUnavailable;

    use super::{IngestStripeWebhookCommand, IngestStripeWebhookError};

    impl Sample for IngestStripeWebhookCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                payload: r#"{"id":"evt_1"}"#.to_owned(),
                signature: "t=1,v1=abc".to_owned(),
            }]
        }
    }

    impl Sample for IngestStripeWebhookError {
        fn samples() -> Vec<Self> {
            vec![
                InvalidWebhookSignature {
                    message: "signature mismatch".to_owned(),
                }
                .into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
