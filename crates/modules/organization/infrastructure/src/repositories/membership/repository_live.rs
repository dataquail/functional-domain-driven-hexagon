use async_trait::async_trait;
use database::rows::MembershipRow;
use database::{Database, translate_database_errors};
use kernel::ddd::{Defect, Failure, OrganizationId, PersistenceUnavailable, Specification, UserId};
use organization_domain::membership::errors::{MembershipMissingError, MembershipNotFound};
use organization_domain::membership::root::MembershipRoot;
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use platform_infra::database::criteria_to_where;

use super::mapper::{COLUMNS, to_domain, to_persistence};

pub struct MembershipRepositoryLive {
    database: Database,
}

impl MembershipRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl MembershipRepository for MembershipRepositoryLive {
    #[tracing::instrument(name = "MembershipRepository.insertOne", skip_all)]
    async fn insert_one(
        &self,
        membership: &MembershipRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        let row = to_persistence(membership);
        self.database
            .exec(
                r#"INSERT INTO "organization".memberships (user_id, organization_id, created_at)
                   VALUES ($1, $2, $3)
                   ON CONFLICT (user_id, organization_id) DO NOTHING"#,
                &[&row.user_id, &row.organization_id, &row.created_at],
            )
            .await
            .map(|_| ())
            .map_err(translate_database_errors)
    }

    #[tracing::instrument(name = "MembershipRepository.deleteOne", skip_all)]
    async fn delete_one(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<(), Failure<MembershipMissingError>> {
        let deleted: Option<MembershipRow> = self
            .database
            .maybe_row(
                r#"DELETE FROM "organization".memberships
                   WHERE user_id = $1 AND organization_id = $2 RETURNING *"#,
                &[&user_id.into_uuid(), &organization_id.into_uuid()],
            )
            .await
            .map_err(translate_database_errors)?;
        deleted.map(|_| ()).ok_or_else(|| {
            MembershipMissingError::from(MembershipNotFound {
                user_id,
                organization_id,
            })
            .into()
        })
    }

    #[tracing::instrument(name = "MembershipRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<MembershipRoot>,
    ) -> Result<Option<MembershipRoot>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let row: Option<MembershipRow> = self
            .database
            .maybe_row(
                &format!(
                    r#"SELECT * FROM "organization".memberships WHERE {} LIMIT 1"#,
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(row.map(to_domain))
    }
}
