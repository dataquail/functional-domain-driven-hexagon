use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};
use todos_domain::todo::errors::{TodoMissingError, TodoNotFound};
use todos_domain::todo::id::TodoId;

use crate::commands::create_todo::command::TodoView;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTodoCommand {
    pub todo_id: TodoId,
    pub organization_id: OrganizationId,
    pub title: String,
    pub completed: bool,
    pub user_id: UserId,
}

impl Message for UpdateTodoCommand {
    type Side = Write;
    const TAG: &'static str = "UpdateTodoCommand";
    type Success = TodoView;
    type Failure = UpdateTodoError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum UpdateTodoError {
    #[error(transparent)]
    TodoNotFound(TodoNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<TodoNotFound> for UpdateTodoError {
    fn from(error: TodoNotFound) -> Self {
        Self::TodoNotFound(error)
    }
}

impl From<PersistenceUnavailable> for UpdateTodoError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

impl From<TodoMissingError> for UpdateTodoError {
    fn from(error: TodoMissingError) -> Self {
        match error {
            TodoMissingError::TodoNotFound(inner) => Self::TodoNotFound(inner),
            TodoMissingError::PersistenceUnavailable(inner) => Self::PersistenceUnavailable(inner),
        }
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
    use todos_domain::todo::errors::TodoNotFound;
    use todos_domain::todo::id::TodoId;
    use uuid::Uuid;

    use super::{UpdateTodoCommand, UpdateTodoError};

    const TODO: TodoId = TodoId::new(Uuid::from_u128(1));

    impl Sample for UpdateTodoCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                todo_id: TODO,
                organization_id: OrganizationId::new(Uuid::from_u128(2)),
                title: "Buy oat milk".to_owned(),
                completed: true,
                user_id: UserId::new(Uuid::from_u128(3)),
            }]
        }
    }

    impl Sample for UpdateTodoError {
        fn samples() -> Vec<Self> {
            vec![
                TodoNotFound { todo_id: TODO }.into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
