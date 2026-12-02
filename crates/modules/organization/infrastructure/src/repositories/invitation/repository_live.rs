use async_trait::async_trait;
use database::rows::InvitationRow;
use database::{Database, translate_database_errors};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification};
use organization_domain::invitation::errors::{InvitationMissingError, InvitationNotFound};
use organization_domain::invitation::root::InvitationRoot;
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use platform_infra::database::{WhereFragment, criteria_to_where};

use super::mapper::{COLUMNS, to_domain, to_persistence};

pub struct InvitationRepositoryLive {
    database: Database,
}

impl InvitationRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

fn filter(
    spec: &Specification<InvitationRoot>,
) -> Result<WhereFragment, Failure<PersistenceUnavailable>> {
    criteria_to_where(spec.criteria(), COLUMNS, 1)
        .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))
}

#[async_trait]
impl InvitationRepository for InvitationRepositoryLive {
    #[tracing::instrument(name = "InvitationRepository.insertOne", skip_all)]
    async fn insert_one(
        &self,
        invitation: &InvitationRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        let row = to_persistence(invitation);
        self.database
            .exec(
                r#"INSERT INTO "organization".invitations (id, organization_id, invitee_email, token,
                   expires_at, accepted_at, revoked_at, created_at)
                   VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"#,
                &[
                    &row.id,
                    &row.organization_id,
                    &row.invitee_email,
                    &row.token,
                    &row.expires_at,
                    &row.accepted_at,
                    &row.revoked_at,
                    &row.created_at,
                ],
            )
            .await
            .map(|_| ())
            .map_err(translate_database_errors)
    }

    #[tracing::instrument(name = "InvitationRepository.updateOne", skip_all)]
    async fn update_one(
        &self,
        invitation: &InvitationRoot,
    ) -> Result<(), Failure<InvitationMissingError>> {
        let row = to_persistence(invitation);
        let updated: Option<InvitationRow> = self
            .database
            .maybe_row(
                r#"UPDATE "organization".invitations SET token = $2, expires_at = $3,
                   accepted_at = $4, revoked_at = $5 WHERE id = $1 RETURNING *"#,
                &[
                    &row.id,
                    &row.token,
                    &row.expires_at,
                    &row.accepted_at,
                    &row.revoked_at,
                ],
            )
            .await
            .map_err(translate_database_errors)?;
        updated.map(|_| ()).ok_or_else(|| {
            InvitationMissingError::from(InvitationNotFound {
                invitation_id: invitation.id,
            })
            .into()
        })
    }

    #[tracing::instrument(name = "InvitationRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<InvitationRoot>,
    ) -> Result<Option<InvitationRoot>, Failure<PersistenceUnavailable>> {
        let filter = filter(spec)?;
        let row: Option<InvitationRow> = self
            .database
            .maybe_row(
                &format!(
                    r#"SELECT * FROM "organization".invitations WHERE {}
                       ORDER BY created_at DESC LIMIT 1"#,
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(row.map(to_domain))
    }

    #[tracing::instrument(name = "InvitationRepository.findMany", skip_all)]
    async fn find_many(
        &self,
        spec: &Specification<InvitationRoot>,
    ) -> Result<Vec<InvitationRoot>, Failure<PersistenceUnavailable>> {
        let filter = filter(spec)?;
        let rows: Vec<InvitationRow> = self
            .database
            .rows(
                &format!(
                    r#"SELECT * FROM "organization".invitations WHERE {}
                       ORDER BY created_at DESC"#,
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(rows.into_iter().map(to_domain).collect())
    }
}
