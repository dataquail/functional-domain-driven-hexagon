use kernel::ddd::PersistenceUnavailable;
use serde::{Deserialize, Serialize};

/// Stripe redelivered an event already claimed: the caller short-circuits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("WebhookEventAlreadyRecorded: {stripe_event_id}")]
pub struct WebhookEventAlreadyRecorded {
    pub stripe_event_id: String,
}

impl WebhookEventAlreadyRecorded {
    pub const TAG: &'static str = "WebhookEventAlreadyRecorded";
}

/// What `insert_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InsertWebhookEventError {
    #[error(transparent)]
    WebhookEventAlreadyRecorded(WebhookEventAlreadyRecorded),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<WebhookEventAlreadyRecorded> for InsertWebhookEventError {
    fn from(error: WebhookEventAlreadyRecorded) -> Self {
        Self::WebhookEventAlreadyRecorded(error)
    }
}

impl From<PersistenceUnavailable> for InsertWebhookEventError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}
