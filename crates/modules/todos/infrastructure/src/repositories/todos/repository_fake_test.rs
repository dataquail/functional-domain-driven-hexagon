use kernel::ddd::{OrganizationId, Spec, Specification};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use todos_domain::ports::repositories::todos_repository::TodosRepository;
use todos_domain::todo::errors::{TodoMissingError, TodoNotFound};
use todos_domain::todo::id::TodoId;
use todos_domain::todo::root::TodoRoot;
use todos_domain::todo::root_ops::{CreateInput, UpdateInput, create, update};
use todos_domain::todo::specification::{for_organization, with_id};
use uuid::Uuid;

use super::repository_fake::TodosRepositoryFake;

const ALICE: TodoId = TodoId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BOB: TodoId = TodoId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const OTHER_ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));

fn buy_milk() -> TodoRoot {
    create(CreateInput {
        id: ALICE,
        organization_id: ORG,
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

#[tokio::test]
async fn insert_stores_the_todo_and_makes_it_findable_by_org_and_id() {
    let repository = TodosRepositoryFake::new();
    repository.insert_one(&buy_milk()).await.unwrap();

    assert_eq!(
        repository
            .find_one(&by_org_and_id(ORG, ALICE))
            .await
            .unwrap(),
        Some(buy_milk())
    );
}

#[tokio::test]
async fn find_one_returns_null_for_an_unknown_id() {
    let repository = TodosRepositoryFake::new();

    assert_eq!(
        repository.find_one(&by_org_and_id(ORG, BOB)).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn find_one_returns_null_when_the_id_exists_but_in_another_org_isolation() {
    let repository = TodosRepositoryFake::new();
    repository.insert_one(&buy_milk()).await.unwrap();

    assert_eq!(
        repository
            .find_one(&by_org_and_id(OTHER_ORG, ALICE))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn update_overwrites_the_stored_todo() {
    let repository = TodosRepositoryFake::new();
    repository.insert_one(&buy_milk()).await.unwrap();
    let later = datetime!(2025-02-01 00:00 UTC);
    let completed = update(
        &buy_milk(),
        UpdateInput {
            title: "Buy milk".to_owned(),
            completed: true,
            now: later,
        },
    );

    repository.update_one(&completed).await.unwrap();

    let found = repository
        .find_one(&by_org_and_id(ORG, ALICE))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((found.completed, found.updated_at), (true, later));
}

#[tokio::test]
async fn update_fails_todo_not_found_when_the_todo_isnt_stored() {
    let repository = TodosRepositoryFake::new();

    let error = repository.update_one(&buy_milk()).await.unwrap_err();

    assert_eq!(error.into_expected().ok(), not_found(ALICE));
}

#[tokio::test]
async fn remove_removes_the_todo() {
    let repository = TodosRepositoryFake::new();
    repository.insert_one(&buy_milk()).await.unwrap();

    repository.delete_one(ORG, ALICE).await.unwrap();

    assert_eq!(
        repository
            .find_one(&by_org_and_id(ORG, ALICE))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn remove_fails_todo_not_found_when_the_todo_isnt_stored() {
    let repository = TodosRepositoryFake::new();

    let error = repository.delete_one(ORG, BOB).await.unwrap_err();

    assert_eq!(error.into_expected().ok(), not_found(BOB));
}

#[tokio::test]
async fn remove_fails_todo_not_found_when_removing_from_the_wrong_org_isolation() {
    let repository = TodosRepositoryFake::new();
    repository.insert_one(&buy_milk()).await.unwrap();

    let error = repository.delete_one(OTHER_ORG, ALICE).await.unwrap_err();

    assert_eq!(error.into_expected().ok(), not_found(ALICE));
    assert_eq!(
        repository
            .find_one(&by_org_and_id(ORG, ALICE))
            .await
            .unwrap(),
        Some(buy_milk())
    );
}
