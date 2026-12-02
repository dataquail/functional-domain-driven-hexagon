use kernel::ddd::{OrganizationId, Spec, UserId};
use kernel::testing::{CryptoFake, FixedClock};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use todos_domain::ports::repositories::todos_repository::TodosRepository;
use todos_domain::todo::specification::{for_organization, with_id};
use todos_infrastructure::repositories::todos::repository_fake::TodosRepositoryFake;
use uuid::Uuid;

use super::command::{CreateTodoCommand, TodoView};
use super::handler::create_todo_handler;

const ALICE: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

struct Harness {
    todos: TodosRepositoryFake,
    crypto: CryptoFake,
}

impl Harness {
    fn new() -> Self {
        Self {
            todos: TodosRepositoryFake::new(),
            crypto: CryptoFake::new(),
        }
    }

    async fn create(&self, title: &str) -> TodoView {
        create_todo_handler(
            &self.todos,
            &FixedClock::at(datetime!(2025-01-01 00:00 UTC)),
            &self.crypto,
            CreateTodoCommand {
                title: title.to_owned(),
                organization_id: ORG,
                user_id: ALICE,
            },
        )
        .await
        .unwrap()
    }
}

#[tokio::test]
async fn inserts_a_todo_scoped_to_the_org_with_completed_false_and_returns_it() {
    let harness = Harness::new();

    let todo = harness.create("Buy milk").await;

    assert_eq!(
        (todo.title.as_str(), todo.completed, todo.organization_id),
        ("Buy milk", false, ORG)
    );
    let stored = harness
        .todos
        .find_one(&Spec::and([with_id(todo.id), for_organization(ORG)]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.title, "Buy milk");
}

#[tokio::test]
async fn each_call_gets_a_unique_id() {
    let harness = Harness::new();

    let a = harness.create("A").await;
    let b = harness.create("B").await;

    assert_ne!(a.id, b.id);
}
