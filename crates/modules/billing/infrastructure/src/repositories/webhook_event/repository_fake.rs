use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use billing_domain::ports::repositories::webhook_event_repository::WebhookEventRepository;
use billing_domain::webhook_event::errors::{InsertWebhookEventError, WebhookEventAlreadyRecorded};
use billing_domain::webhook_event::webhook_event_record_value_object::WebhookEventRecord;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};
use time::OffsetDateTime;

/// In-memory `WebhookEventRepository` for use-case tests; each instance has its own log.
#[derive(Default)]
pub struct WebhookEventRepositoryFake {
    store: Mutex<HashMap<String, WebhookEventRecord>>,
}

impl WebhookEventRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<String, WebhookEventRecord>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl WebhookEventRepository for WebhookEventRepositoryFake {
    async fn insert_one(
        &self,
        stripe_event_id: &str,
    ) -> Result<(), Failure<InsertWebhookEventError>> {
        let mut store = self.store();
        if store.contains_key(stripe_event_id) {
            return Err(InsertWebhookEventError::from(WebhookEventAlreadyRecorded {
                stripe_event_id: stripe_event_id.to_owned(),
            })
            .into());
        }
        store.insert(
            stripe_event_id.to_owned(),
            WebhookEventRecord {
                stripe_event_id: stripe_event_id.to_owned(),
                received_at: OffsetDateTime::now_utc(),
            },
        );
        Ok(())
    }

    async fn find_one(
        &self,
        spec: &Specification<WebhookEventRecord>,
    ) -> Result<Option<WebhookEventRecord>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|record| spec.is_satisfied_by(record))
            .cloned())
    }
}
