use async_trait::async_trait;
use database::rows::UserRow;
use database::{
    Database, DatabaseErrorKind, translate_database_errors, translate_persistence_unavailable,
};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification, UserId};
use platform_infra::database::criteria_to_where;
use user_domain::ports::repositories::user_repository::UserRepository;
use user_domain::user::errors::{
    InsertUserError, UserAlreadyExists, UserMissingError, UserNotFound,
};
use user_domain::user::root::UserRoot;

use super::mapper::{COLUMNS, to_domain, to_persistence};

pub struct UserRepositoryLive {
    database: Database,
}

impl UserRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

fn missing(id: UserId) -> Failure<UserMissingError> {
    UserMissingError::from(UserNotFound { user_id: id }).into()
}

#[async_trait]
impl UserRepository for UserRepositoryLive {
    #[tracing::instrument(name = "UserRepository.insertOne", skip_all)]
    async fn insert_one(&self, user: &UserRoot) -> Result<(), Failure<InsertUserError>> {
        let row = to_persistence(user);
        let inserted = self
            .database
            .exec(
                r#"INSERT INTO "user".users (id, email, country, street, postal_code, created_at, updated_at)
                   VALUES ($1, $2, $3, $4, $5, $6, $7)"#,
                &[
                    &row.id,
                    &row.email,
                    &row.country,
                    &row.street,
                    &row.postal_code,
                    &row.created_at,
                    &row.updated_at,
                ],
            )
            .await;
        match inserted {
            Ok(_) => Ok(()),
            Err(failure) => match translate_persistence_unavailable(failure)? {
                error if error.kind == DatabaseErrorKind::UniqueViolation => {
                    Err(InsertUserError::from(UserAlreadyExists {
                        email: user.email.clone(),
                    })
                    .into())
                }
                error => Err(Failure::Defect(Defect::new(error))),
            },
        }
    }

    #[tracing::instrument(name = "UserRepository.updateOne", skip_all)]
    async fn update_one(&self, user: &UserRoot) -> Result<(), Failure<UserMissingError>> {
        let row = to_persistence(user);
        let updated: Option<UserRow> = self
            .database
            .maybe_row(
                r#"UPDATE "user".users SET email = $2, country = $3, street = $4, postal_code = $5,
                   updated_at = $6 WHERE id = $1 RETURNING *"#,
                &[
                    &row.id,
                    &row.email,
                    &row.country,
                    &row.street,
                    &row.postal_code,
                    &row.updated_at,
                ],
            )
            .await
            .map_err(translate_database_errors)?;
        updated.map(|_| ()).ok_or_else(|| missing(user.id))
    }

    #[tracing::instrument(name = "UserRepository.deleteOne", skip_all)]
    async fn delete_one(&self, id: UserId) -> Result<(), Failure<UserMissingError>> {
        let deleted: Option<UserRow> = self
            .database
            .maybe_row(
                r#"DELETE FROM "user".users WHERE id = $1 RETURNING *"#,
                &[&id.into_uuid()],
            )
            .await
            .map_err(translate_database_errors)?;
        deleted.map(|_| ()).ok_or_else(|| missing(id))
    }

    /// `LIMIT 1` is safe: every spec used here selects at most one row (the id, the unique email).
    #[tracing::instrument(name = "UserRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<UserRoot>,
    ) -> Result<Option<UserRoot>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let row: Option<UserRow> = self
            .database
            .maybe_row(
                &format!(
                    r#"SELECT * FROM "user".users WHERE {} LIMIT 1"#,
                    filter.text
                ),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        row.map(to_domain)
            .transpose()
            .map_err(|invalid| Failure::Defect(Defect::new(invalid)))
    }
}
