use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

use crate::webhook_event::errors::InsertWebhookEventError;
use crate::webhook_event::webhook_event_record_value_object::WebhookEventRecord;

/// `insert_one` is the idempotency claim: a redelivered event id fails with
/// `WebhookEventAlreadyRecorded`, and the database, not the use case, makes that race-free.
#[async_trait]
pub trait WebhookEventRepository: Send + Sync + 'static {
    async fn insert_one(
        &self,
        stripe_event_id: &str,
    ) -> Result<(), Failure<InsertWebhookEventError>>;

    async fn find_one(
        &self,
        spec: &Specification<WebhookEventRecord>,
    ) -> Result<Option<WebhookEventRecord>, Failure<PersistenceUnavailable>>;
}
