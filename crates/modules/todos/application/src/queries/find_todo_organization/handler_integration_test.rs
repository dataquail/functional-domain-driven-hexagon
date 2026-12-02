use database::Database;
use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use todos_domain::todo::id::TodoId;
use uuid::Uuid;

use super::handler::find_todo_organization_handler;
use super::query::{FindTodoOrganizationQuery, TodoOrganizationView};

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const OTHER_ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const TODO: TodoId = TodoId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const UNKNOWN_TODO: TodoId =
    TodoId::new(Uuid::from_u128(0x4444_4444_4444_4444_4444_4444_4444_4444));

async fn seeded() -> Database {
    let database = integration_database(&["todos.todos", "organization.organizations"]).await;
    database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, 'Owner', now(), now(), null), ($2, 'Other', now(), now(), null)"#,
            &[&ORG.into_uuid(), &OTHER_ORG.into_uuid()],
        )
        .await
        .unwrap();
    database
        .exec(
            "INSERT INTO todos.todos (id, organization_id, title, completed, created_at, updated_at)
             VALUES ($1, $2, 'Buy milk', false, now(), now())",
            &[&TODO.into_uuid(), &ORG.into_uuid()],
        )
        .await
        .unwrap();
    database
}

async fn find(
    database: &Database,
    organization_id: OrganizationId,
    todo_id: TodoId,
) -> Option<TodoOrganizationView> {
    find_todo_organization_handler(
        database,
        FindTodoOrganizationQuery {
            organization_id,
            todo_id,
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn returns_the_todos_organization_when_the_ids_match() {
    let database = seeded().await;

    assert_eq!(
        find(&database, ORG, TODO).await,
        Some(TodoOrganizationView {
            organization_id: ORG
        })
    );
}

#[tokio::test]
async fn returns_null_for_a_todo_that_lives_in_a_different_organization() {
    let database = seeded().await;

    assert_eq!(find(&database, OTHER_ORG, TODO).await, None);
}

#[tokio::test]
async fn returns_null_for_an_unknown_todo() {
    let database = seeded().await;

    assert_eq!(find(&database, ORG, UNKNOWN_TODO).await, None);
}
