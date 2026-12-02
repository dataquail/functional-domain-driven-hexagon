use database::Database;
use kernel::ddd::{OrganizationId, Spec, Specification};
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::macros::datetime;
use todos_domain::ports::repositories::todos_repository::TodosRepository;
use todos_domain::todo::errors::{TodoMissingError, TodoNotFound};
use todos_domain::todo::id::TodoId;
use todos_domain::todo::root::TodoRoot;
use todos_domain::todo::root_ops::{CreateInput, UpdateInput, create, update};
use todos_domain::todo::specification::{for_organization, with_id};
use uuid::Uuid;

use super::repository_live::TodosRepositoryLive;

const ALICE: TodoId = TodoId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BOB: TodoId = TodoId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ORG_A: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const ORG_B: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));

fn buy_milk() -> TodoRoot {
    create(CreateInput {
        id: ALICE,
        organization_id: ORG_A,
        title: "Buy milk".to_owned(),
        now: datetime!(2025-01-01 00:00 UTC),
    })
}

fn by_org_and_id(organization_id: OrganizationId, id: TodoId) -> Specification<TodoRoot> {
    Spec::and([with_id(id), for_organization(organization_id)])
}

fn not_found(todo_id: TodoId) -> Option<TodoMissingError> {
    Some(TodoNotFound { todo_id }.into())
}

/// `todos.organization_id` references `"organization".organizations`, which this module may not
/// write through its own code, so both organizations are seeded as raw rows.
async fn repository() -> (Database, TodosRepositoryLive) {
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
    (database.clone(), TodosRepositoryLive::new(database))
}

#[tokio::test]
async fn insert_persists_the_todo_with_its_org_and_decodes_it_back_via_find_one() {
    let (_, repository) = repository().await;
    repository.insert_one(&buy_milk()).await.unwrap();

    assert_eq!(
        repository
            .find_one(&by_org_and_id(ORG_A, ALICE))
            .await
            .unwrap(),
        Some(buy_milk())
    );
}

#[tokio::test]
async fn find_one_returns_null_for_an_unknown_id() {
    let (_, repository) = repository().await;

    assert_eq!(
        repository
            .find_one(&by_org_and_id(ORG_A, BOB))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn find_one_returns_null_when_the_todo_belongs_to_another_org_tenant_isolation() {
    let (_, repository) = repository().await;
    repository.insert_one(&buy_milk()).await.unwrap();

    assert_eq!(
        repository
            .find_one(&by_org_and_id(ORG_B, ALICE))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn update_overwrites_title_completed_and_updated_at() {
    let (_, repository) = repository().await;
    repository.insert_one(&buy_milk()).await.unwrap();
    let later = datetime!(2025-02-01 00:00 UTC);
    let completed = update(
        &buy_milk(),
        UpdateInput {
            title: "Buy oat milk".to_owned(),
            completed: true,
            now: later,
        },
    );

    repository.update_one(&completed).await.unwrap();

    let found = repository
        .find_one(&by_org_and_id(ORG_A, ALICE))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (found.title, found.completed, found.updated_at),
        ("Buy oat milk".to_owned(), true, later)
    );
}

#[tokio::test]
async fn update_fails_todo_not_found_when_the_todo_isnt_stored() {
    let (_, repository) = repository().await;

    let error = repository.update_one(&buy_milk()).await.unwrap_err();

    assert_eq!(error.into_expected().ok(), not_found(ALICE));
}

#[tokio::test]
async fn remove_deletes_the_row() {
    let (_, repository) = repository().await;
    repository.insert_one(&buy_milk()).await.unwrap();

    repository.delete_one(ORG_A, ALICE).await.unwrap();

    assert_eq!(
        repository
            .find_one(&by_org_and_id(ORG_A, ALICE))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn remove_fails_todo_not_found_and_leaves_the_row_when_removing_from_the_wrong_org() {
    let (_, repository) = repository().await;
    repository.insert_one(&buy_milk()).await.unwrap();

    let error = repository.delete_one(ORG_B, ALICE).await.unwrap_err();

    assert_eq!(error.into_expected().ok(), not_found(ALICE));
    assert_eq!(
        repository
            .find_one(&by_org_and_id(ORG_A, ALICE))
            .await
            .unwrap(),
        Some(buy_milk())
    );
}

#[tokio::test]
async fn remove_fails_todo_not_found_when_the_todo_isnt_stored() {
    let (_, repository) = repository().await;

    let error = repository.delete_one(ORG_A, BOB).await.unwrap_err();

    assert_eq!(error.into_expected().ok(), not_found(BOB));
}

#[tokio::test]
async fn transaction_rolls_back_inserts_when_the_body_fails_surfaces_typed_error() {
    let (database, repository) = repository().await;

    let rolled_back: Result<(), TodoNotFound> = database
        .with_transaction(async {
            repository.insert_one(&buy_milk()).await.unwrap();
            Err(TodoNotFound { todo_id: BOB })
        })
        .await
        .unwrap();

    assert_eq!(rolled_back, Err(TodoNotFound { todo_id: BOB }));
    assert_eq!(
        repository
            .find_one(&by_org_and_id(ORG_A, ALICE))
            .await
            .unwrap(),
        None
    );
}
