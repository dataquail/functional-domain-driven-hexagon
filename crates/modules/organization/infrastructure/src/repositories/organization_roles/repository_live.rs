use async_trait::async_trait;
use database::rows::OrganizationRoleRow;
use database::{Database, text_array, translate_database_errors, uuid_array};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification};
use organization_domain::organization_roles::root::OrganizationRolesRoot;
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use platform_infra::database::criteria_to_where;

use super::mapper::{COLUMNS, to_domain};

pub struct OrganizationRolesRepositoryLive {
    database: Database,
}

impl OrganizationRolesRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl OrganizationRolesRepository for OrganizationRolesRepositoryLive {
    /// Replaces the pair's row set with what the aggregate holds. `with_transaction` joins the
    /// command's unit of work when one is open, so the DELETE and INSERT are always atomic.
    #[tracing::instrument(name = "OrganizationRolesRepository.upsertOne", skip_all)]
    async fn upsert_one(
        &self,
        organization_roles: &OrganizationRolesRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        let user_id = organization_roles.user_id.into_uuid();
        let organization_id = organization_roles.organization_id.into_uuid();
        let roles = text_array(
            organization_roles
                .roles
                .iter()
                .map(|issued| issued.role.as_str()),
        );
        let issuers = uuid_array(
            organization_roles
                .roles
                .iter()
                .map(|issued| issued.issued_by.into_uuid()),
        );
        self.database
            .with_transaction(async {
                self.database
                    .exec(
                        r#"DELETE FROM "organization".organization_roles
                           WHERE user_id = $1 AND organization_id = $2"#,
                        &[&user_id, &organization_id],
                    )
                    .await?;
                // `unnest` over empty arrays yields no rows, so revoking everything needs no guard.
                self.database
                    .exec(
                        r#"INSERT INTO "organization".organization_roles
                             (organization_id, user_id, role, issued_by)
                           SELECT $1, $2, granted.role, granted.issued_by
                           FROM unnest($3::text[], $4::uuid[]) AS granted(role, issued_by)"#,
                        &[&organization_id, &user_id, &roles, &issuers],
                    )
                    .await
            })
            .await
            .and_then(|inner| inner)
            .map(|_| ())
            .map_err(translate_database_errors)
    }

    #[tracing::instrument(name = "OrganizationRolesRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<OrganizationRolesRoot>,
    ) -> Result<Option<OrganizationRolesRoot>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let rows: Vec<OrganizationRoleRow> = self
            .database
            .rows(
                &format!(
                    r#"SELECT organization_id, user_id, role, issued_by, created_at
                       FROM "organization".organization_roles WHERE {}"#,
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(to_domain(&rows))
    }
}
