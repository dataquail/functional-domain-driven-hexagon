use database::Database;
use kernel::ddd::{Failure, UserId};
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::OffsetDateTime;
use time::macros::datetime;
use user_domain::ports::repositories::user_repository::UserRepository;
use user_domain::user::errors::{
    InsertUserError, UserAlreadyExists, UserMissingError, UserNotFound,
};
use user_domain::user::root::UserRoot;
use user_domain::user::root_ops::{CreateInput, UpdateAddressInput, create, update_address};
use user_domain::user::specification::{with_email, with_id};
use user_domain::user::value_objects::address_value_object::AddressValueObject;
use uuid::Uuid;

use super::repository_live::UserRepositoryLive;

const ALICE: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BOB: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);
const LATER: OffsetDateTime = datetime!(2025-02-01 0:00 UTC);

fn user(id: UserId, email: &str) -> UserRoot {
    create(CreateInput {
        id,
        email: email.to_owned(),
        address: Some(AddressValueObject::new("USA", "123 Main St", "12345").unwrap()),
        now: NOW,
    })
    .user
}

fn alice() -> UserRoot {
    user(ALICE, "alice@example.com")
}

async fn repository() -> (Database, UserRepositoryLive) {
    let database = integration_database(&["user.users"]).await;
    (database.clone(), UserRepositoryLive::new(database))
}

#[tokio::test]
async fn insert_persists_the_user_and_decodes_it_back_via_find_one_with_id() {
    let (_, repository) = repository().await;
    repository.insert_one(&alice()).await.unwrap();

    let found = repository.find_one(&with_id(ALICE)).await.unwrap();
    assert_eq!(found, Some(alice()));
}

#[tokio::test]
async fn insert_fails_user_already_exists_on_duplicate_email() {
    let (_, repository) = repository().await;
    repository.insert_one(&alice()).await.unwrap();

    assert_eq!(
        repository
            .insert_one(&user(BOB, "alice@example.com"))
            .await
            .unwrap_err()
            .into_expected()
            .unwrap(),
        InsertUserError::UserAlreadyExists(UserAlreadyExists {
            email: "alice@example.com".to_owned()
        })
    );
}

#[tokio::test]
async fn find_one_returns_none_for_an_unknown_id() {
    let (_, repository) = repository().await;

    assert_eq!(repository.find_one(&with_id(ALICE)).await.unwrap(), None);
}

#[tokio::test]
async fn find_one_returns_the_user_when_the_email_matches() {
    let (_, repository) = repository().await;
    repository.insert_one(&alice()).await.unwrap();

    let found = repository
        .find_one(&with_email("alice@example.com"))
        .await
        .unwrap();
    assert_eq!(found.map(|user| user.id), Some(ALICE));
}

#[tokio::test]
async fn find_one_returns_none_when_no_user_has_the_email() {
    let (_, repository) = repository().await;

    let found = repository
        .find_one(&with_email("nobody@example.com"))
        .await
        .unwrap();
    assert_eq!(found, None);
}

#[tokio::test]
async fn update_overwrites_address_and_updated_at() {
    let (_, repository) = repository().await;
    repository.insert_one(&alice()).await.unwrap();
    let input = UpdateAddressInput {
        country: Some("Canada".to_owned()),
        ..UpdateAddressInput::default()
    };
    let updated = update_address(&alice(), input, LATER).unwrap().user;

    repository.update_one(&updated).await.unwrap();

    let found = repository.find_one(&with_id(ALICE)).await.unwrap().unwrap();
    assert_eq!(
        found.address.as_ref().map(AddressValueObject::country),
        Some("Canada")
    );
    assert_eq!(found.updated_at, LATER);
}

#[tokio::test]
async fn update_fails_user_not_found_when_the_user_is_not_stored() {
    let (_, repository) = repository().await;

    assert_eq!(
        repository
            .update_one(&alice())
            .await
            .unwrap_err()
            .into_expected()
            .unwrap(),
        UserMissingError::UserNotFound(UserNotFound { user_id: ALICE })
    );
}

#[tokio::test]
async fn delete_deletes_the_row() {
    let (_, repository) = repository().await;
    repository.insert_one(&alice()).await.unwrap();

    repository.delete_one(ALICE).await.unwrap();

    assert_eq!(repository.find_one(&with_id(ALICE)).await.unwrap(), None);
}

#[tokio::test]
async fn delete_fails_user_not_found_when_the_user_is_not_stored() {
    let (_, repository) = repository().await;

    assert_eq!(
        repository
            .delete_one(ALICE)
            .await
            .unwrap_err()
            .into_expected()
            .unwrap(),
        UserMissingError::UserNotFound(UserNotFound { user_id: ALICE })
    );
}

#[tokio::test]
async fn a_transaction_commits_inserts_when_the_body_succeeds() {
    let (database, repository) = repository().await;

    let committed: Result<(), Failure<InsertUserError>> = database
        .with_transaction(repository.insert_one(&alice()))
        .await
        .unwrap();
    committed.unwrap();

    let found = repository
        .find_one(&with_email("alice@example.com"))
        .await
        .unwrap();
    assert!(found.is_some());
}

#[tokio::test]
async fn a_transaction_rolls_back_inserts_when_the_body_fails() {
    let (database, repository) = repository().await;

    let rolled_back: Result<(), UserNotFound> = database
        .with_transaction(async {
            repository.insert_one(&alice()).await.unwrap();
            Err(UserNotFound { user_id: BOB })
        })
        .await
        .unwrap();
    assert_eq!(rolled_back, Err(UserNotFound { user_id: BOB }));

    let found = repository
        .find_one(&with_email("alice@example.com"))
        .await
        .unwrap();
    assert_eq!(found, None);
}
