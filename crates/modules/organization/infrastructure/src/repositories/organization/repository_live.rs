use async_trait::async_trait;
use database::rows::OrganizationRow;
use database::{Database, translate_database_errors};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification};
use organization_domain::organization::errors::{OrganizationMissingError, OrganizationNotFound};
use organization_domain::organization::root::OrganizationRoot;
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use platform_infra::database::criteria_to_where;

use super::mapper::{COLUMNS, to_domain, to_persistence};

pub struct OrganizationRepositoryLive {
    database: Database,
}

impl OrganizationRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl OrganizationRepository for OrganizationRepositoryLive {
    #[tracing::instrument(name = "OrganizationRepository.insertOne", skip_all)]
    async fn insert_one(
        &self,
        organization: &OrganizationRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        let row = to_persistence(organization);
        self.database
            .exec(
                r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
                   VALUES ($1, $2, $3, $4, $5)"#,
                &[
                    &row.id,
                    &row.name,
                    &row.created_at,
                    &row.updated_at,
                    &row.deleted_at,
                ],
            )
            .await
            .map(|_| ())
            .map_err(translate_database_errors)
    }

    #[tracing::instrument(name = "OrganizationRepository.updateOne", skip_all)]
    async fn update_one(
        &self,
        organization: &OrganizationRoot,
    ) -> Result<(), Failure<OrganizationMissingError>> {
        let row = to_persistence(organization);
        let updated: Option<OrganizationRow> = self
            .database
            .maybe_row(
                r#"UPDATE "organization".organizations SET name = $2, updated_at = $3,
                   deleted_at = $4 WHERE id = $1 RETURNING *"#,
                &[&row.id, &row.name, &row.updated_at, &row.deleted_at],
            )
            .await
            .map_err(translate_database_errors)?;
        updated.map(|_| ()).ok_or_else(|| {
            OrganizationMissingError::from(OrganizationNotFound {
                organization_id: organization.id,
            })
            .into()
        })
    }

    #[tracing::instrument(name = "OrganizationRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<OrganizationRoot>,
    ) -> Result<Option<OrganizationRoot>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let row: Option<OrganizationRow> = self
            .database
            .maybe_row(
                &format!(
                    r#"SELECT * FROM "organization".organizations WHERE {} LIMIT 1"#,
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(row.map(to_domain))
    }
}
