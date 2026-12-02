use async_trait::async_trait;
use billing_domain::ports::repositories::webhook_event_repository::WebhookEventRepository;
use billing_domain::webhook_event::errors::{InsertWebhookEventError, WebhookEventAlreadyRecorded};
use billing_domain::webhook_event::webhook_event_record_value_object::WebhookEventRecord;
use database::rows::WebhookEventRow;
use database::{Database, translate_database_errors};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification};
use platform_infra::database::criteria_to_where;

use super::mapper::{COLUMNS, to_domain};

pub struct WebhookEventRepositoryLive {
    database: Database,
}

impl WebhookEventRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl WebhookEventRepository for WebhookEventRepositoryLive {
    /// `ON CONFLICT DO NOTHING` rather than a unique violation, which would abort the delivery's
    /// transaction; an empty `RETURNING` is the redelivery.
    #[tracing::instrument(name = "WebhookEventRepository.insertOne", skip_all)]
    async fn insert_one(
        &self,
        stripe_event_id: &str,
    ) -> Result<(), Failure<InsertWebhookEventError>> {
        let claimed: Option<WebhookEventRow> = self
            .database
            .maybe_row(
                "INSERT INTO billing.webhook_events (stripe_event_id) VALUES ($1) \
                 ON CONFLICT (stripe_event_id) DO NOTHING RETURNING *",
                &[&stripe_event_id],
            )
            .await
            .map_err(translate_database_errors)?;
        claimed.map(|_| ()).ok_or_else(|| {
            InsertWebhookEventError::from(WebhookEventAlreadyRecorded {
                stripe_event_id: stripe_event_id.to_owned(),
            })
            .into()
        })
    }

    #[tracing::instrument(name = "WebhookEventRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<WebhookEventRecord>,
    ) -> Result<Option<WebhookEventRecord>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let row: Option<WebhookEventRow> = self
            .database
            .maybe_row(
                &format!(
                    "SELECT * FROM billing.webhook_events WHERE {} LIMIT 1",
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(row.map(to_domain))
    }
}
