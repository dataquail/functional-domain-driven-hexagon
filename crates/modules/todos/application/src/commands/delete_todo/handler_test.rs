use kernel::ddd::{OrganizationId, Spec, UserId};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use todos_domain::ports::repositories::todos_repository::TodosRepository;
use todos_domain::todo::errors::TodoNotFound;
use todos_domain::todo::id::TodoId;
use todos_domain::todo::root_ops::{CreateInput, create};
use todos_domain::todo::specification::{for_organization, with_id};
use todos_infrastructure::repositories::todos::repository_fake::TodosRepositoryFake;
use uuid::Uuid;

use super::command::{DeleteTodoCommand, DeleteTodoError};
use super::handler::delete_todo_handler;

const TODO: TodoId = TodoId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ALICE: UserId = UserId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const OTHER_ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));

async fn seeded() -> TodosRepositoryFake {
    let todos = TodosRepositoryFake::new();
    todos
        .insert_one(&create(CreateInput {
            id: TODO,
            organization_id: ORG,
            title: "Buy milk".to_owned(),
            now: datetime!(2025-01-01 00:00 UTC),
        }))
        .await
        .unwrap();
    todos
}

async fn delete(
    todos: &TodosRepositoryFake,
    organization_id: OrganizationId,
) -> Result<(), DeleteTodoError> {
    delete_todo_handler(
        todos,
        DeleteTodoCommand {
            todo_id: TODO,
            organization_id,
            user_id: ALICE,
        },
    )
    .await
    .map_err(|failure| failure.into_expected().unwrap())
}

#[tokio::test]
async fn removes_the_todo_from_the_repository() {
    let todos = seeded().await;

    delete(&todos, ORG).await.unwrap();

    assert_eq!(
        todos
            .find_one(&Spec::and([with_id(TODO), for_organization(ORG)]))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn fails_todo_not_found_when_the_todo_doesnt_exist() {
    let todos = TodosRepositoryFake::new();

    assert_eq!(
        delete(&todos, ORG).await,
        Err(TodoNotFound { todo_id: TODO }.into())
    );
}

#[tokio::test]
async fn fails_todo_not_found_when_the_todo_belongs_to_a_different_org_tenant_isolation() {
    let todos = seeded().await;

    assert_eq!(
        delete(&todos, OTHER_ORG).await,
        Err(TodoNotFound { todo_id: TODO }.into())
    );
    let still_there = todos
        .find_one(&Spec::and([with_id(TODO), for_organization(ORG)]))
        .await
        .unwrap();
    assert_eq!(still_there.map(|todo| todo.id), Some(TODO));
}
