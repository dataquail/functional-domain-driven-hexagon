use kernel::ddd::{OrganizationId, Spec, UserId};
use kernel::testing::FixedClock;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use todos_domain::ports::repositories::todos_repository::TodosRepository;
use todos_domain::todo::errors::TodoNotFound;
use todos_domain::todo::id::TodoId;
use todos_domain::todo::root_ops::{CreateInput, create};
use todos_domain::todo::specification::{for_organization, with_id};
use todos_infrastructure::repositories::todos::repository_fake::TodosRepositoryFake;
use uuid::Uuid;

use super::command::{CompleteTodoCommand, CompleteTodoError};
use super::handler::complete_todo_handler;
use crate::commands::create_todo::command::TodoView;

const TODO: TodoId = TodoId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const USER: UserId = UserId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const OTHER_ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const NOW: OffsetDateTime = datetime!(2025-01-01 00:00 UTC);

async fn seeded() -> TodosRepositoryFake {
    let todos = TodosRepositoryFake::new();
    todos
        .insert_one(&create(CreateInput {
            id: TODO,
            organization_id: ORG,
            title: "Buy milk".to_owned(),
            now: NOW,
        }))
        .await
        .unwrap();
    todos
}

async fn complete(
    todos: &TodosRepositoryFake,
    organization_id: OrganizationId,
) -> Result<TodoView, CompleteTodoError> {
    complete_todo_handler(
        todos,
        &FixedClock::at(NOW),
        CompleteTodoCommand {
            todo_id: TODO,
            organization_id,
            user_id: USER,
        },
    )
    .await
    .map_err(|failure| failure.into_expected().unwrap())
}

#[tokio::test]
async fn marks_the_todo_done_preserving_its_title() {
    let todos = seeded().await;

    let completed = complete(&todos, ORG).await.unwrap();

    assert_eq!(
        (completed.completed, completed.title.as_str()),
        (true, "Buy milk")
    );
    let stored = todos
        .find_one(&Spec::and([with_id(TODO), for_organization(ORG)]))
        .await
        .unwrap()
        .unwrap();
    assert!(stored.completed);
}

#[tokio::test]
async fn fails_todo_not_found_for_an_unknown_todo() {
    let todos = TodosRepositoryFake::new();

    assert_eq!(
        complete(&todos, ORG).await,
        Err(TodoNotFound { todo_id: TODO }.into())
    );
}

#[tokio::test]
async fn fails_todo_not_found_across_a_tenant_boundary() {
    let todos = seeded().await;

    assert!(complete(&todos, OTHER_ORG).await.is_err());
}
