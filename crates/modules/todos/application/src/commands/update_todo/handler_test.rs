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

use super::command::{UpdateTodoCommand, UpdateTodoError};
use super::handler::update_todo_handler;
use crate::commands::create_todo::command::TodoView;

const TODO: TodoId = TodoId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ALICE: UserId = UserId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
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

async fn update(
    todos: &TodosRepositoryFake,
    organization_id: OrganizationId,
    title: &str,
    completed: bool,
) -> Result<TodoView, UpdateTodoError> {
    update_todo_handler(
        todos,
        &FixedClock::at(NOW),
        UpdateTodoCommand {
            todo_id: TODO,
            organization_id,
            title: title.to_owned(),
            completed,
            user_id: ALICE,
        },
    )
    .await
    .map_err(|failure| failure.into_expected().unwrap())
}

#[tokio::test]
async fn overwrites_title_and_completed_and_returns_the_updated_todo() {
    let todos = seeded().await;

    let updated = update(&todos, ORG, "Buy oat milk", true).await.unwrap();

    assert_eq!(
        (updated.title.as_str(), updated.completed),
        ("Buy oat milk", true)
    );
    let stored = todos
        .find_one(&Spec::and([with_id(TODO), for_organization(ORG)]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (stored.title.as_str(), stored.completed),
        ("Buy oat milk", true)
    );
}

#[tokio::test]
async fn fails_todo_not_found_when_the_todo_doesnt_exist() {
    let todos = TodosRepositoryFake::new();

    assert_eq!(
        update(&todos, ORG, "x", false).await,
        Err(TodoNotFound { todo_id: TODO }.into())
    );
}

#[tokio::test]
async fn fails_todo_not_found_when_the_todo_belongs_to_a_different_org_tenant_isolation() {
    let todos = seeded().await;

    assert_eq!(
        update(&todos, OTHER_ORG, "x", false).await,
        Err(TodoNotFound { todo_id: TODO }.into())
    );
}
