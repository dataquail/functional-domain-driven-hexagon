use async_trait::async_trait;
use auth_domain::ports::repositories::session_repository::SessionRepository;
use auth_domain::session::errors::{RevokeSessionError, SessionMissingError, SessionNotFound};
use auth_domain::session::id::SessionId;
use auth_domain::session::root::SessionRoot;
use database::rows::SessionRow;
use database::{Database, translate_database_errors};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification};
use platform_infra::database::criteria_to_where;

use super::mapper::{COLUMNS, to_domain, to_persistence};

pub struct SessionRepositoryLive {
    database: Database,
}

impl SessionRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl SessionRepository for SessionRepositoryLive {
    #[tracing::instrument(name = "SessionRepository.insertOne", skip_all)]
    async fn insert_one(
        &self,
        session: &SessionRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        let row = to_persistence(session);
        self.database
            .exec(
                "INSERT INTO auth.sessions (id, user_id, subject, expires_at, absolute_expires_at, \
                 revoked_at, created_at, last_used_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                &[
                    &row.id,
                    &row.user_id,
                    &row.subject,
                    &row.expires_at,
                    &row.absolute_expires_at,
                    &row.revoked_at,
                    &row.created_at,
                    &row.last_used_at,
                ],
            )
            .await
            .map(|_| ())
            .map_err(translate_database_errors)
    }

    /// `LIMIT 1` is safe: every spec used here selects at most one row (the primary key).
    #[tracing::instrument(name = "SessionRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<SessionRoot>,
    ) -> Result<Option<SessionRoot>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let row: Option<SessionRow> = self
            .database
            .maybe_row(
                &format!("SELECT * FROM auth.sessions WHERE {} LIMIT 1", filter.text),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(row.map(to_domain))
    }

    #[tracing::instrument(name = "SessionRepository.deleteOne", skip_all)]
    async fn delete_one(&self, id: SessionId) -> Result<(), Failure<RevokeSessionError>> {
        let revoked: Option<SessionRow> = self
            .database
            .maybe_row(
                "UPDATE auth.sessions SET revoked_at = now() \
                 WHERE id = $1 AND revoked_at IS NULL RETURNING *",
                &[&id.into_uuid()],
            )
            .await
            .map_err(translate_database_errors)?;
        revoked
            .map(|_| ())
            .ok_or_else(|| RevokeSessionError::from(SessionNotFound { session_id: id }).into())
    }

    /// Writes the sliding fields alone, and only on an unrevoked session.
    #[tracing::instrument(name = "SessionRepository.updateOne", skip_all)]
    async fn update_one(&self, session: &SessionRoot) -> Result<(), Failure<SessionMissingError>> {
        let updated: Option<SessionRow> = self
            .database
            .maybe_row(
                "UPDATE auth.sessions SET expires_at = $2, last_used_at = $3 \
                 WHERE id = $1 AND revoked_at IS NULL RETURNING *",
                &[
                    &session.id.into_uuid(),
                    &session.expires_at,
                    &session.last_used_at,
                ],
            )
            .await
            .map_err(translate_database_errors)?;
        updated.map(|_| ()).ok_or_else(|| {
            SessionMissingError::from(SessionNotFound {
                session_id: session.id,
            })
            .into()
        })
    }
}
