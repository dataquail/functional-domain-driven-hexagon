use auth_domain::api_token::id::ApiTokenId;
use auth_domain::api_token::root::ApiTokenRoot;
use auth_domain::api_token::root_ops::{MintInput, mint, touch};
use auth_domain::api_token::specification::{for_user, with_hash, with_id};
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::repository_fake::ApiTokenRepositoryFake;

const ID_A: ApiTokenId =
    ApiTokenId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ID_B: ApiTokenId =
    ApiTokenId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ID_MISSING: ApiTokenId =
    ApiTokenId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));
const USER: UserId = UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const OTHER_USER: UserId = UserId::new(Uuid::from_u128(0x4444_4444_4444_4444_4444_4444_4444_4444));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn make(id: ApiTokenId, user_id: UserId, hash: &str, created_at: OffsetDateTime) -> ApiTokenRoot {
    mint(MintInput {
        id,
        user_id,
        token_hash: hash.to_owned(),
        prefix: "pat_abcd1234".to_owned(),
        label: "ci".to_owned(),
        now: created_at,
        expires_at: Some(created_at + Duration::days(90)),
    })
}

#[tokio::test]
async fn insert_find_one_by_id_and_by_hash_round_trip() {
    let repo = ApiTokenRepositoryFake::new();
    repo.insert_one(&make(ID_A, USER, "hash-A", NOW))
        .await
        .unwrap();

    let by_id = repo.find_one(&with_id(ID_A)).await.unwrap().unwrap();
    let by_hash = repo.find_one(&with_hash("hash-A")).await.unwrap().unwrap();
    assert_eq!((by_id.id, by_hash.id), (ID_A, ID_A));
}

#[tokio::test]
async fn find_one_returns_null_when_absent_absence_is_not_an_error() {
    let repo = ApiTokenRepositoryFake::new();

    assert_eq!(repo.find_one(&with_id(ID_MISSING)).await.unwrap(), None);
    assert_eq!(repo.find_one(&with_hash("nope")).await.unwrap(), None);
}

#[tokio::test]
async fn find_many_for_user_returns_only_the_callers_active_tokens_newest_first() {
    let repo = ApiTokenRepositoryFake::new();
    repo.insert_one(&make(ID_A, USER, "a", NOW)).await.unwrap();
    repo.insert_one(&make(ID_B, USER, "b", NOW + Duration::hours(1)))
        .await
        .unwrap();
    repo.insert_one(&make(ID_MISSING, OTHER_USER, "c", NOW))
        .await
        .unwrap();

    let mine = repo.find_many(&for_user(USER)).await.unwrap();
    assert_eq!(
        mine.iter().map(|token| token.id).collect::<Vec<_>>(),
        [ID_B, ID_A]
    );
}

#[tokio::test]
async fn delete_soft_revokes_a_second_delete_fails_not_found_find_many_hides_it() {
    let repo = ApiTokenRepositoryFake::new();
    repo.insert_one(&make(ID_A, USER, "a", NOW)).await.unwrap();

    repo.delete_one(ID_A).await.unwrap();

    let found = repo.find_one(&with_id(ID_A)).await.unwrap().unwrap();
    assert!(found.revoked_at.is_some());
    assert_eq!(repo.find_many(&for_user(USER)).await.unwrap().len(), 0);
    assert!(repo.delete_one(ID_A).await.is_err());
}

#[tokio::test]
async fn update_advances_last_used_at_for_an_active_token_and_fails_not_found_when_revoked() {
    let repo = ApiTokenRepositoryFake::new();
    let seed = make(ID_A, USER, "a", NOW);
    repo.insert_one(&seed).await.unwrap();
    let later = NOW + Duration::hours(2);

    repo.update_one(&touch(&seed, later)).await.unwrap();

    let found = repo.find_one(&with_id(ID_A)).await.unwrap().unwrap();
    assert_eq!(found.last_used_at, later);
    repo.delete_one(ID_A).await.unwrap();
    assert!(repo.update_one(&touch(&seed, later)).await.is_err());
}
