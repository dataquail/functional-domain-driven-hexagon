use auth_domain::api_token::id::ApiTokenId;
use auth_domain::api_token::root::ApiTokenRoot;
use auth_domain::api_token::root_ops::{MintInput, mint, touch};
use auth_domain::api_token::specification::{for_user, with_hash, with_id};
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::repository_live::ApiTokenRepositoryLive;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ID_A: ApiTokenId =
    ApiTokenId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ID_B: ApiTokenId =
    ApiTokenId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn make(id: ApiTokenId, hash: &str, created_at: OffsetDateTime) -> ApiTokenRoot {
    mint(MintInput {
        id,
        user_id: USER,
        token_hash: hash.to_owned(),
        prefix: "pat_abcd1234".to_owned(),
        label: "ci".to_owned(),
        now: created_at,
        expires_at: Some(created_at + Duration::days(90)),
    })
}

async fn repository() -> ApiTokenRepositoryLive {
    let database = integration_database(&["auth.api_tokens", "user.users"]).await;
    seed_user(&database, USER.into_uuid(), "tokens@example.com").await;
    ApiTokenRepositoryLive::new(database)
}

#[tokio::test]
async fn insert_find_one_by_id_and_by_hash_round_trip_a_token_through_the_db() {
    let repo = repository().await;
    repo.insert_one(&make(ID_A, "hash-A", NOW)).await.unwrap();

    let by_id = repo.find_one(&with_id(ID_A)).await.unwrap();
    let by_hash = repo.find_one(&with_hash("hash-A")).await.unwrap();
    assert_eq!(by_id, Some(make(ID_A, "hash-A", NOW)));
    assert_eq!(by_hash.map(|token| token.id), Some(ID_A));
}

#[tokio::test]
async fn find_one_returns_null_for_an_unknown_hash_absence_is_not_an_error() {
    let repo = repository().await;

    assert_eq!(repo.find_one(&with_hash("missing")).await.unwrap(), None);
}

#[tokio::test]
async fn find_many_for_user_returns_active_tokens_newest_first_and_hides_revoked() {
    let repo = repository().await;
    repo.insert_one(&make(ID_A, "a", NOW)).await.unwrap();
    repo.insert_one(&make(ID_B, "b", NOW + Duration::hours(1)))
        .await
        .unwrap();
    repo.delete_one(ID_A).await.unwrap();

    let mine = repo.find_many(&for_user(USER)).await.unwrap();
    assert_eq!(
        mine.iter().map(|token| token.id).collect::<Vec<_>>(),
        [ID_B]
    );
}

#[tokio::test]
async fn delete_soft_revokes_and_a_second_delete_is_reported_as_not_found() {
    let repo = repository().await;
    repo.insert_one(&make(ID_A, "a", NOW)).await.unwrap();

    repo.delete_one(ID_A).await.unwrap();

    let found = repo.find_one(&with_id(ID_A)).await.unwrap().unwrap();
    assert!(found.revoked_at.is_some());
    assert!(repo.delete_one(ID_A).await.is_err());
}

#[tokio::test]
async fn update_persists_last_used_at_for_an_active_token() {
    let repo = repository().await;
    let seed = make(ID_A, "a", NOW);
    repo.insert_one(&seed).await.unwrap();
    let later = NOW + Duration::hours(2);

    repo.update_one(&touch(&seed, later)).await.unwrap();

    let found = repo.find_one(&with_id(ID_A)).await.unwrap().unwrap();
    assert_eq!(found.last_used_at, later);
    assert_eq!(found.expires_at, seed.expires_at);
}
