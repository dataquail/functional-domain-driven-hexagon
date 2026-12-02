use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};
use todos_domain::todo::errors::{TodoMissingError, TodoNotFound};
use todos_domain::todo::id::TodoId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteTodoCommand {
    pub todo_id: TodoId,
    pub organization_id: OrganizationId,
    pub user_id: UserId,
}

impl Message for DeleteTodoCommand {
    type Side = Write;
    const TAG: &'static str = "DeleteTodoCommand";
    type Success = ();
    type Failure = DeleteTodoError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum DeleteTodoError {
    #[error(transparent)]
    TodoNotFound(TodoNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<TodoNotFound> for DeleteTodoError {
    fn from(error: TodoNotFound) -> Self {
        Self::TodoNotFound(error)
    }
}

impl From<PersistenceUnavailable> for DeleteTodoError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

impl From<TodoMissingError> for DeleteTodoError {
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

    use super::{DeleteTodoCommand, DeleteTodoError};

    const TODO: TodoId = TodoId::new(Uuid::from_u128(1));

    impl Sample for DeleteTodoCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                todo_id: TODO,
                organization_id: OrganizationId::new(Uuid::from_u128(2)),
                user_id: UserId::new(Uuid::from_u128(3)),
            }]
        }
    }

    impl Sample for DeleteTodoError {
        fn samples() -> Vec<Self> {
            vec![
                TodoNotFound { todo_id: TODO }.into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
