use cqrs::{Message, Read};
use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use serde::{Deserialize, Serialize};
use todos_domain::todo::id::TodoId;

/// Backs the per-item `todo` resource. Scoped to both ids, so a todo living in another
/// organization reads as absent: tenant isolation folded into resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindTodoOrganizationQuery {
    pub organization_id: OrganizationId,
    pub todo_id: TodoId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoOrganizationView {
    pub organization_id: OrganizationId,
}

impl Message for FindTodoOrganizationQuery {
    type Side = Read;
    const TAG: &'static str = "FindTodoOrganizationQuery";
    type Success = Option<TodoOrganizationView>;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::OrganizationId;
    use todos_domain::todo::id::TodoId;
    use uuid::Uuid;

    use super::{FindTodoOrganizationQuery, TodoOrganizationView};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(1));

    impl Sample for FindTodoOrganizationQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: ORGANIZATION,
                todo_id: TodoId::new(Uuid::from_u128(2)),
            }]
        }
    }

    impl Sample for TodoOrganizationView {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: ORGANIZATION,
            }]
        }
    }
}
