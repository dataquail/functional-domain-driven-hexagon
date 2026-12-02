use async_trait::async_trait;
use auth_domain::api_token::errors::{ApiTokenMissingError, ApiTokenNotFound};
use auth_domain::api_token::id::ApiTokenId;
use auth_domain::api_token::root::ApiTokenRoot;
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use database::rows::ApiTokenRow;
use database::{Database, translate_database_errors};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification};
use platform_infra::database::{WhereFragment, criteria_to_where};

use super::mapper::{COLUMNS, to_domain, to_persistence};

pub struct ApiTokenRepositoryLive {
    database: Database,
}

impl ApiTokenRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

fn filter(
    spec: &Specification<ApiTokenRoot>,
) -> Result<WhereFragment, Failure<PersistenceUnavailable>> {
    criteria_to_where(spec.criteria(), COLUMNS, 1)
        .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))
}

fn missing() -> Failure<ApiTokenMissingError> {
    ApiTokenMissingError::from(ApiTokenNotFound {}).into()
}

#[async_trait]
impl ApiTokenRepository for ApiTokenRepositoryLive {
    #[tracing::instrument(name = "ApiTokenRepository.insertOne", skip_all)]
    async fn insert_one(
        &self,
        token: &ApiTokenRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        let row = to_persistence(token);
        self.database
            .exec(
                "INSERT INTO auth.api_tokens (id, user_id, token_hash, prefix, label, expires_at, \
                 revoked_at, created_at, last_used_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
                &[
                    &row.id,
                    &row.user_id,
                    &row.token_hash,
                    &row.prefix,
                    &row.label,
                    &row.expires_at,
                    &row.revoked_at,
                    &row.created_at,
                    &row.last_used_at,
                ],
            )
            .await
            .map(|_| ())
            .map_err(translate_database_errors)
    }

    /// `LIMIT 1` is safe: every spec used here selects at most one row (the id, the unique hash).
    #[tracing::instrument(name = "ApiTokenRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<ApiTokenRoot>,
    ) -> Result<Option<ApiTokenRoot>, Failure<PersistenceUnavailable>> {
        let filter = filter(spec)?;
        let row: Option<ApiTokenRow> = self
            .database
            .maybe_row(
                &format!(
                    "SELECT * FROM auth.api_tokens WHERE {} LIMIT 1",
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(row.map(to_domain))
    }

    #[tracing::instrument(name = "ApiTokenRepository.findMany", skip_all)]
    async fn find_many(
        &self,
        spec: &Specification<ApiTokenRoot>,
    ) -> Result<Vec<ApiTokenRoot>, Failure<PersistenceUnavailable>> {
        let filter = filter(spec)?;
        let rows: Vec<ApiTokenRow> = self
            .database
            .rows(
                &format!(
                    "SELECT * FROM auth.api_tokens WHERE {} ORDER BY created_at DESC",
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(rows.into_iter().map(to_domain).collect())
    }

    #[tracing::instrument(name = "ApiTokenRepository.deleteOne", skip_all)]
    async fn delete_one(&self, id: ApiTokenId) -> Result<(), Failure<ApiTokenMissingError>> {
        let revoked: Option<ApiTokenRow> = self
            .database
            .maybe_row(
                "UPDATE auth.api_tokens SET revoked_at = now() \
                 WHERE id = $1 AND revoked_at IS NULL RETURNING *",
                &[&id.into_uuid()],
            )
            .await
            .map_err(translate_database_errors)?;
        revoked.map(|_| ()).ok_or_else(missing)
    }

    /// Writes `last_used_at` alone, and only on an active token.
    #[tracing::instrument(name = "ApiTokenRepository.updateOne", skip_all)]
    async fn update_one(&self, token: &ApiTokenRoot) -> Result<(), Failure<ApiTokenMissingError>> {
        let updated: Option<ApiTokenRow> = self
            .database
            .maybe_row(
                "UPDATE auth.api_tokens SET last_used_at = $2 \
                 WHERE id = $1 AND revoked_at IS NULL RETURNING *",
                &[&token.id.into_uuid(), &token.last_used_at],
            )
            .await
            .map_err(translate_database_errors)?;
        updated.map(|_| ()).ok_or_else(missing)
    }
}
