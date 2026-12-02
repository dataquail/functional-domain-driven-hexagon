use cqrs::{Message, Read};
use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use serde::{Deserialize, Serialize};
use todos_domain::todo::id::TodoId;

/// One organization's todos, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListTodosQuery {
    pub organization_id: OrganizationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListTodosTodoView {
    pub id: TodoId,
    pub title: String,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListTodosResultView {
    pub todos: Vec<ListTodosTodoView>,
}

impl Message for ListTodosQuery {
    type Side = Read;
    const TAG: &'static str = "ListTodosQuery";
    type Success = ListTodosResultView;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::OrganizationId;
    use todos_domain::todo::id::TodoId;
    use uuid::Uuid;

    use super::{ListTodosQuery, ListTodosResultView, ListTodosTodoView};

    impl Sample for ListTodosQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: OrganizationId::new(Uuid::from_u128(1)),
            }]
        }
    }

    impl Sample for ListTodosResultView {
        fn samples() -> Vec<Self> {
            vec![
                Self { todos: vec![] },
                Self {
                    todos: vec![ListTodosTodoView {
                        id: TodoId::new(Uuid::from_u128(2)),
                        title: "Buy milk".to_owned(),
                        completed: false,
                    }],
                },
            ]
        }
    }
}
