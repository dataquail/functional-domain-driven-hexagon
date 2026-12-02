use database::Database;
use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::OffsetDateTime;
use time::macros::datetime;
use todos_domain::ports::repositories::todos_repository::TodosRepository;
use todos_domain::todo::id::TodoId;
use todos_domain::todo::root_ops::{CreateInput, create};
use todos_infrastructure::repositories::todos::repository_live::TodosRepositoryLive;
use uuid::Uuid;

use super::handler::list_todos_handler;
use super::query::ListTodosQuery;

const ALICE: TodoId = TodoId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BOB: TodoId = TodoId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const CAROL: TodoId = TodoId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const ORG_A: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const ORG_B: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));

/// `todos.organization_id` references `"organization".organizations`, seeded as raw rows.
async fn database_with_orgs() -> Database {
    let database = integration_database(&["todos.todos", "organization.organizations"]).await;
    for (id, name) in [(ORG_A, "Acme"), (ORG_B, "Beta")] {
        database
            .exec(
                r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
                   VALUES ($1, $2, now(), now(), null)"#,
                &[&id.into_uuid(), &name],
            )
            .await
            .unwrap();
    }
    database
}

async fn seed(
    database: &Database,
    id: TodoId,
    organization_id: OrganizationId,
    title: &str,
    now: OffsetDateTime,
) {
    TodosRepositoryLive::new(database.clone())
        .insert_one(&create(CreateInput {
            id,
            organization_id,
            title: title.to_owned(),
            now,
        }))
        .await
        .unwrap();
}

async fn titles(database: &Database, organization_id: OrganizationId) -> Vec<String> {
    list_todos_handler(database, ListTodosQuery { organization_id })
        .await
        .unwrap()
        .todos
        .into_iter()
        .map(|todo| todo.title)
        .collect()
}

#[tokio::test]
async fn returns_only_the_requested_orgs_rows_ordered_by_created_at_desc() {
    let database = database_with_orgs().await;
    seed(
        &database,
        ALICE,
        ORG_A,
        "alice",
        datetime!(2025-01-01 00:00 UTC),
    )
    .await;
    seed(
        &database,
        BOB,
        ORG_A,
        "bob",
        datetime!(2025-02-01 00:00 UTC),
    )
    .await;
    seed(
        &database,
        CAROL,
        ORG_B,
        "carol-in-org-b",
        datetime!(2025-03-01 00:00 UTC),
    )
    .await;

    assert_eq!(titles(&database, ORG_A).await, vec!["bob", "alice"]);
}

#[tokio::test]
async fn returns_empty_for_an_org_with_no_todos() {
    let database = database_with_orgs().await;
    seed(
        &database,
        ALICE,
        ORG_A,
        "alice",
        datetime!(2025-01-01 00:00 UTC),
    )
    .await;

    assert_eq!(titles(&database, ORG_B).await, Vec::<String>::new());
}
