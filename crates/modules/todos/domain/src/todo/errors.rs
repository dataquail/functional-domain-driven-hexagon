use kernel::ddd::PersistenceUnavailable;
use serde::{Deserialize, Serialize};

use super::id::TodoId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("TodoNotFound: {todo_id}")]
pub struct TodoNotFound {
    pub todo_id: TodoId,
}

impl TodoNotFound {
    pub const TAG: &'static str = "TodoNotFound";
}

/// What `update_one` and `delete_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TodoMissingError {
    #[error(transparent)]
    TodoNotFound(TodoNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<TodoNotFound> for TodoMissingError {
    fn from(error: TodoNotFound) -> Self {
        Self::TodoNotFound(error)
    }
}

impl From<PersistenceUnavailable> for TodoMissingError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}
