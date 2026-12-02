use async_trait::async_trait;
use auth_domain::device_grant::errors::{DeviceGrantMissingError, DeviceGrantNotFound};
use auth_domain::device_grant::id::DeviceGrantId;
use auth_domain::device_grant::root::DeviceGrantRoot;
use auth_domain::ports::repositories::device_grant_repository::DeviceGrantRepository;
use database::rows::DeviceGrantRow;
use database::{Database, translate_database_errors};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification};
use platform_infra::database::criteria_to_where;

use super::mapper::{COLUMNS, to_domain, to_persistence};

pub struct DeviceGrantRepositoryLive {
    database: Database,
}

impl DeviceGrantRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

fn missing() -> Failure<DeviceGrantMissingError> {
    DeviceGrantMissingError::from(DeviceGrantNotFound {}).into()
}

#[async_trait]
impl DeviceGrantRepository for DeviceGrantRepositoryLive {
    #[tracing::instrument(name = "DeviceGrantRepository.insertOne", skip_all)]
    async fn insert_one(
        &self,
        grant: &DeviceGrantRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        let row = to_persistence(grant);
        self.database
            .exec(
                "INSERT INTO auth.device_grants (id, device_code_hash, user_code, status, user_id, \
                 created_at, expires_at, approved_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                &[
                    &row.id,
                    &row.device_code_hash,
                    &row.user_code,
                    &row.status,
                    &row.user_id,
                    &row.created_at,
                    &row.expires_at,
                    &row.approved_at,
                ],
            )
            .await
            .map(|_| ())
            .map_err(translate_database_errors)
    }

    /// `LIMIT 1` is safe: both specs used here select a unique column.
    #[tracing::instrument(name = "DeviceGrantRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<DeviceGrantRoot>,
    ) -> Result<Option<DeviceGrantRoot>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let row: Option<DeviceGrantRow> = self
            .database
            .maybe_row(
                &format!(
                    "SELECT * FROM auth.device_grants WHERE {} LIMIT 1",
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(row.map(to_domain))
    }

    #[tracing::instrument(name = "DeviceGrantRepository.updateOne", skip_all)]
    async fn update_one(
        &self,
        grant: &DeviceGrantRoot,
    ) -> Result<(), Failure<DeviceGrantMissingError>> {
        let row = to_persistence(grant);
        let updated: Option<DeviceGrantRow> = self
            .database
            .maybe_row(
                "UPDATE auth.device_grants SET status = $2, user_id = $3, approved_at = $4 \
                 WHERE id = $1 RETURNING *",
                &[&row.id, &row.status, &row.user_id, &row.approved_at],
            )
            .await
            .map_err(translate_database_errors)?;
        updated.map(|_| ()).ok_or_else(missing)
    }

    #[tracing::instrument(name = "DeviceGrantRepository.deleteOne", skip_all)]
    async fn delete_one(&self, id: DeviceGrantId) -> Result<(), Failure<DeviceGrantMissingError>> {
        let deleted: Option<DeviceGrantRow> = self
            .database
            .maybe_row(
                "DELETE FROM auth.device_grants WHERE id = $1 RETURNING *",
                &[&id.into_uuid()],
            )
            .await
            .map_err(translate_database_errors)?;
        deleted.map(|_| ()).ok_or_else(missing)
    }
}
