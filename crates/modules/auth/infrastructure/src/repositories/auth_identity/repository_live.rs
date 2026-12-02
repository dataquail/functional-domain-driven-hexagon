use async_trait::async_trait;
use auth_domain::auth_identity::root::AuthIdentityRoot;
use auth_domain::ports::repositories::auth_identity_repository::AuthIdentityRepository;
use database::rows::AuthIdentityRow;
use database::{Database, translate_database_errors};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification};
use platform_infra::database::criteria_to_where;

use super::mapper::{COLUMNS, to_domain};

pub struct AuthIdentityRepositoryLive {
    database: Database,
}

impl AuthIdentityRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl AuthIdentityRepository for AuthIdentityRepositoryLive {
    /// `LIMIT 1` is safe: every spec used here selects at most one row (the unique subject).
    #[tracing::instrument(name = "AuthIdentityRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<AuthIdentityRoot>,
    ) -> Result<Option<AuthIdentityRoot>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let row: Option<AuthIdentityRow> = self
            .database
            .maybe_row(
                &format!(
                    "SELECT * FROM auth.auth_identities WHERE {} LIMIT 1",
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(row.map(to_domain))
    }

    #[tracing::instrument(name = "AuthIdentityRepository.insertOne", skip_all)]
    async fn insert_one(
        &self,
        identity: &AuthIdentityRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        self.database
            .exec(
                "INSERT INTO auth.auth_identities (subject, user_id, provider, created_at) \
                 VALUES ($1, $2, $3, now())",
                &[
                    &identity.subject,
                    &identity.user_id.into_uuid(),
                    &identity.provider,
                ],
            )
            .await
            .map(|_| ())
            .map_err(translate_database_errors)
    }
}
