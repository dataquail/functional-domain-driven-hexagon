use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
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

use super::repository_fake::UserRepositoryFake;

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

#[tokio::test]
async fn insert_stores_the_user_and_makes_it_findable_by_id() {
    let repository = UserRepositoryFake::new();
    repository.insert_one(&alice()).await.unwrap();

    let found = repository.find_one(&with_id(ALICE)).await.unwrap();
    assert_eq!(found, Some(alice()));
}

#[tokio::test]
async fn insert_fails_user_already_exists_when_email_is_already_taken() {
    let repository = UserRepositoryFake::new();
    repository.insert_one(&alice()).await.unwrap();

    let clashing = user(BOB, "alice@example.com");
    assert_eq!(
        repository
            .insert_one(&clashing)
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
    let repository = UserRepositoryFake::new();

    assert_eq!(repository.find_one(&with_id(ALICE)).await.unwrap(), None);
}

#[tokio::test]
async fn find_one_returns_the_user_when_the_email_matches() {
    let repository = UserRepositoryFake::new();
    repository.insert_one(&alice()).await.unwrap();

    let found = repository
        .find_one(&with_email("alice@example.com"))
        .await
        .unwrap();
    assert_eq!(found.map(|user| user.id), Some(ALICE));
}

#[tokio::test]
async fn find_one_returns_none_when_no_user_has_the_email() {
    let repository = UserRepositoryFake::new();

    let found = repository
        .find_one(&with_email("nobody@example.com"))
        .await
        .unwrap();
    assert_eq!(found, None);
}

#[tokio::test]
async fn update_overwrites_the_stored_user() {
    let repository = UserRepositoryFake::new();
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
    let repository = UserRepositoryFake::new();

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
async fn delete_removes_the_user() {
    let repository = UserRepositoryFake::new();
    repository.insert_one(&alice()).await.unwrap();

    repository.delete_one(ALICE).await.unwrap();

    assert_eq!(repository.find_one(&with_id(ALICE)).await.unwrap(), None);
}

#[tokio::test]
async fn delete_fails_user_not_found_when_the_user_is_not_stored() {
    let repository = UserRepositoryFake::new();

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
async fn each_instance_gets_its_own_store() {
    let first = UserRepositoryFake::new();
    first.insert_one(&alice()).await.unwrap();

    let second = UserRepositoryFake::new();
    let found = second
        .find_one(&with_email("alice@example.com"))
        .await
        .unwrap();
    assert_eq!(found, None);
}
