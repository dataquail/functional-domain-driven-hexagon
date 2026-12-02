use async_trait::async_trait;
use database::rows::TodoRow;
use database::{Database, translate_database_errors};
use kernel::ddd::{Defect, Failure, OrganizationId, PersistenceUnavailable, Specification};
use platform_infra::database::criteria_to_where;
use todos_domain::ports::repositories::todos_repository::TodosRepository;
use todos_domain::todo::errors::{TodoMissingError, TodoNotFound};
use todos_domain::todo::id::TodoId;
use todos_domain::todo::root::TodoRoot;

use super::mapper::{COLUMNS, to_domain, to_persistence};

pub struct TodosRepositoryLive {
    database: Database,
}

impl TodosRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

fn missing(todo_id: TodoId) -> Failure<TodoMissingError> {
    TodoMissingError::from(TodoNotFound { todo_id }).into()
}

#[async_trait]
impl TodosRepository for TodosRepositoryLive {
    #[tracing::instrument(name = "TodosRepository.insertOne", skip_all)]
    async fn insert_one(&self, todo: &TodoRoot) -> Result<(), Failure<PersistenceUnavailable>> {
        let row = to_persistence(todo);
        self.database
            .exec(
                "INSERT INTO todos.todos (id, organization_id, title, completed, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6)",
                &[
                    &row.id,
                    &row.organization_id,
                    &row.title,
                    &row.completed,
                    &row.created_at,
                    &row.updated_at,
                ],
            )
            .await
            .map(|_| ())
            .map_err(translate_database_errors)
    }

    /// Scoped on the organization as well as the id: an update aimed at another organization's
    /// todo matches no row.
    #[tracing::instrument(name = "TodosRepository.updateOne", skip_all)]
    async fn update_one(&self, todo: &TodoRoot) -> Result<(), Failure<TodoMissingError>> {
        let row = to_persistence(todo);
        let updated: Option<TodoRow> = self
            .database
            .maybe_row(
                "UPDATE todos.todos SET title = $3, completed = $4, updated_at = $5
                 WHERE id = $1 AND organization_id = $2 RETURNING *",
                &[
                    &row.id,
                    &row.organization_id,
                    &row.title,
                    &row.completed,
                    &row.updated_at,
                ],
            )
            .await
            .map_err(translate_database_errors)?;
        updated.map(|_| ()).ok_or_else(|| missing(todo.id))
    }

    #[tracing::instrument(name = "TodosRepository.deleteOne", skip_all)]
    async fn delete_one(
        &self,
        organization_id: OrganizationId,
        id: TodoId,
    ) -> Result<(), Failure<TodoMissingError>> {
        let deleted: Option<TodoRow> = self
            .database
            .maybe_row(
                "DELETE FROM todos.todos WHERE id = $1 AND organization_id = $2 RETURNING *",
                &[&id.into_uuid(), &organization_id.into_uuid()],
            )
            .await
            .map_err(translate_database_errors)?;
        deleted.map(|_| ()).ok_or_else(|| missing(id))
    }

    /// `LIMIT 1` is safe because every spec used here pins the primary key.
    #[tracing::instrument(name = "TodosRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<TodoRoot>,
    ) -> Result<Option<TodoRoot>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let row: Option<TodoRow> = self
            .database
            .maybe_row(
                &format!("SELECT * FROM todos.todos WHERE {} LIMIT 1", filter.text),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(row.map(to_domain))
    }
}
