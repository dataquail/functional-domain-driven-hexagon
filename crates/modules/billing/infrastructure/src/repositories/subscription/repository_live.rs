use async_trait::async_trait;
use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::subscription::errors::{
    InsertSubscriptionError, SubscriptionAlreadyExistsForOrganization,
};
use billing_domain::subscription::root::SubscriptionRoot;
use database::rows::SubscriptionRow;
use database::{
    Database, DatabaseErrorKind, translate_database_errors, translate_persistence_unavailable,
};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification};
use platform_infra::database::criteria_to_where;

use super::mapper::{COLUMNS, to_domain, to_persistence};

pub struct SubscriptionRepositoryLive {
    database: Database,
}

impl SubscriptionRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl SubscriptionRepository for SubscriptionRepositoryLive {
    #[tracing::instrument(name = "SubscriptionRepository.insertOne", skip_all)]
    async fn insert_one(
        &self,
        subscription: &SubscriptionRoot,
    ) -> Result<(), Failure<InsertSubscriptionError>> {
        let row = to_persistence(subscription);
        let inserted = self
            .database
            .exec(
                "INSERT INTO billing.subscriptions (id, organization_id, stripe_customer_id, \
                 stripe_subscription_id, status, current_period_end, created_at, updated_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                &[
                    &row.id,
                    &row.organization_id,
                    &row.stripe_customer_id,
                    &row.stripe_subscription_id,
                    &row.status,
                    &row.current_period_end,
                    &row.created_at,
                    &row.updated_at,
                ],
            )
            .await;
        match inserted {
            Ok(_) => Ok(()),
            Err(failure) => match translate_persistence_unavailable(failure)? {
                error if error.kind == DatabaseErrorKind::UniqueViolation => Err(
                    InsertSubscriptionError::from(SubscriptionAlreadyExistsForOrganization {
                        organization_id: subscription.organization_id,
                    })
                    .into(),
                ),
                error => Err(Failure::Defect(Defect::new(error))),
            },
        }
    }

    #[tracing::instrument(name = "SubscriptionRepository.updateOne", skip_all)]
    async fn update_one(
        &self,
        subscription: &SubscriptionRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        let row = to_persistence(subscription);
        self.database
            .exec(
                "UPDATE billing.subscriptions SET status = $2, current_period_end = $3, \
                 updated_at = $4 WHERE id = $1",
                &[
                    &row.id,
                    &row.status,
                    &row.current_period_end,
                    &row.updated_at,
                ],
            )
            .await
            .map(|_| ())
            .map_err(translate_database_errors)
    }

    #[tracing::instrument(name = "SubscriptionRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<SubscriptionRoot>,
    ) -> Result<Option<SubscriptionRoot>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let row: Option<SubscriptionRow> = self
            .database
            .maybe_row(
                &format!(
                    "SELECT * FROM billing.subscriptions WHERE {} LIMIT 1",
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(row.map(to_domain))
    }
}
