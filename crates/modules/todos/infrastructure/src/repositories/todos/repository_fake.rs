use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, Specification};
use todos_domain::ports::repositories::todos_repository::TodosRepository;
use todos_domain::todo::errors::{TodoMissingError, TodoNotFound};
use todos_domain::todo::id::TodoId;
use todos_domain::todo::root::TodoRoot;

/// In-memory `TodosRepository` for use-case tests; each instance has its own store. A write
/// aimed at the wrong organization behaves like a missing row, as the live `WHERE` does.
#[derive(Default)]
pub struct TodosRepositoryFake {
    store: Mutex<HashMap<TodoId, TodoRoot>>,
}

impl TodosRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<TodoId, TodoRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn missing(todo_id: TodoId) -> Failure<TodoMissingError> {
    TodoMissingError::from(TodoNotFound { todo_id }).into()
}

#[async_trait]
impl TodosRepository for TodosRepositoryFake {
    async fn insert_one(&self, todo: &TodoRoot) -> Result<(), Failure<PersistenceUnavailable>> {
        self.store().insert(todo.id, todo.clone());
        Ok(())
    }

    async fn update_one(&self, todo: &TodoRoot) -> Result<(), Failure<TodoMissingError>> {
        let mut store = self.store();
        match store.get_mut(&todo.id) {
            Some(stored) if stored.organization_id == todo.organization_id => {
                *stored = todo.clone();
                Ok(())
            }
            _ => Err(missing(todo.id)),
        }
    }

    async fn delete_one(
        &self,
        organization_id: OrganizationId,
        id: TodoId,
    ) -> Result<(), Failure<TodoMissingError>> {
        let mut store = self.store();
        match store.get(&id) {
            Some(stored) if stored.organization_id == organization_id => {
                store.remove(&id);
                Ok(())
            }
            _ => Err(missing(id)),
        }
    }

    async fn find_one(
        &self,
        spec: &Specification<TodoRoot>,
    ) -> Result<Option<TodoRoot>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|todo| spec.is_satisfied_by(todo))
            .cloned())
    }
}
