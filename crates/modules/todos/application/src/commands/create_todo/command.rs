use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use todos_domain::todo::id::TodoId;
use todos_domain::todo::root::TodoRoot;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTodoCommand {
    pub title: String,
    pub organization_id: OrganizationId,
    pub user_id: UserId,
}

/// The stored todo, as every todo command answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoView {
    pub id: TodoId,
    pub organization_id: OrganizationId,
    pub title: String,
    pub completed: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl From<TodoRoot> for TodoView {
    fn from(todo: TodoRoot) -> Self {
        Self {
            id: todo.id,
            organization_id: todo.organization_id,
            title: todo.title,
            completed: todo.completed,
            created_at: todo.created_at,
            updated_at: todo.updated_at,
        }
    }
}

impl Message for CreateTodoCommand {
    type Side = Write;
    const TAG: &'static str = "CreateTodoCommand";
    type Success = TodoView;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, UserId};
    use time::OffsetDateTime;
    use todos_domain::todo::id::TodoId;
    use uuid::Uuid;

    use super::{CreateTodoCommand, TodoView};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(1));

    impl Sample for CreateTodoCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                title: "Buy milk".to_owned(),
                organization_id: ORGANIZATION,
                user_id: UserId::new(Uuid::from_u128(2)),
            }]
        }
    }

    impl Sample for TodoView {
        fn samples() -> Vec<Self> {
            vec![Self {
                id: TodoId::new(Uuid::from_u128(3)),
                organization_id: ORGANIZATION,
                title: "Buy milk".to_owned(),
                completed: false,
                created_at: OffsetDateTime::UNIX_EPOCH,
                updated_at: OffsetDateTime::UNIX_EPOCH,
            }]
        }
    }
}
