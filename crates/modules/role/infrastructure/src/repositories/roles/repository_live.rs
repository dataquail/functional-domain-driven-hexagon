use async_trait::async_trait;
use database::rows::PlatformRoleRow;
use database::{Database, text_array, translate_database_errors};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification};
use platform_infra::database::criteria_to_where;
use role_domain::ports::repositories::roles_repository::RolesRepository;
use role_domain::roles::root::RolesRoot;

use super::mapper::{COLUMNS, role_names, to_domain};

pub struct RolesRepositoryLive {
    database: Database,
}

impl RolesRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl RolesRepository for RolesRepositoryLive {
    /// Replaces the user's row set with what the aggregate holds. `with_transaction` joins the
    /// command's unit of work when one is open, so the DELETE and INSERT are always atomic.
    #[tracing::instrument(name = "RolesRepository.upsertOne", skip_all)]
    async fn upsert_one(&self, roles: &RolesRoot) -> Result<(), Failure<PersistenceUnavailable>> {
        let user_id = roles.user_id.into_uuid();
        let names = text_array(role_names(roles));
        self.database
            .with_transaction(async {
                self.database
                    .exec("DELETE FROM platform.roles WHERE user_id = $1", &[&user_id])
                    .await?;
                // `unnest` over an empty array yields no rows, so revoking everything needs no guard.
                self.database
                    .exec(
                        "INSERT INTO platform.roles (user_id, role) \
                         SELECT $1, role FROM unnest($2::text[]) AS role",
                        &[&user_id, &names],
                    )
                    .await
            })
            .await
            .and_then(|inner| inner)
            .map(|_| ())
            .map_err(translate_database_errors)
    }

    /// The spec pins the user id, so every matched row belongs to one aggregate.
    #[tracing::instrument(name = "RolesRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<RolesRoot>,
    ) -> Result<Option<RolesRoot>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let rows: Vec<PlatformRoleRow> = self
            .database
            .rows(
                &format!(
                    "SELECT user_id, role, granted_at FROM platform.roles WHERE {}",
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(to_domain(&rows))
    }
}
