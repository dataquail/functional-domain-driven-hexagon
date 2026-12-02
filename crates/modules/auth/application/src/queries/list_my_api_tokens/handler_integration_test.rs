use auth_domain::api_token::id::ApiTokenId;
use auth_domain::api_token::root::ApiTokenRoot;
use auth_domain::api_token::root_ops::{MintInput, mint};
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use auth_infrastructure::repositories::api_token::repository_live::ApiTokenRepositoryLive;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::handler::list_my_api_tokens_handler;
use super::query::ListMyApiTokensQuery;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const OTHER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn token(id: u128, user_id: UserId, created_at: OffsetDateTime) -> ApiTokenRoot {
    mint(MintInput {
        id: ApiTokenId::new(Uuid::from_u128(id)),
        user_id,
        token_hash: format!("hash-{id}"),
        prefix: "pat_abcd1234".to_owned(),
        label: "ci".to_owned(),
        now: created_at,
        expires_at: Some(created_at + Duration::days(90)),
    })
}

async fn listed(seed: &[ApiTokenRoot], revoked: &[ApiTokenId]) -> Vec<ApiTokenId> {
    let database = integration_database(&["auth.api_tokens", "user.users"]).await;
    seed_user(&database, USER.into_uuid(), "mine@example.com").await;
    seed_user(&database, OTHER.into_uuid(), "theirs@example.com").await;
    let tokens = ApiTokenRepositoryLive::new(database.clone());
    for token in seed {
        tokens.insert_one(token).await.unwrap();
    }
    for id in revoked {
        tokens.delete_one(*id).await.unwrap();
    }
    list_my_api_tokens_handler(&database, ListMyApiTokensQuery { user_id: USER })
        .await
        .unwrap()
        .into_iter()
        .map(|view| view.id)
        .collect()
}

#[tokio::test]
async fn returns_only_the_callers_tokens() {
    let mine = token(1, USER, NOW);
    let newer = token(2, USER, NOW + Duration::hours(1));

    let ids = listed(&[mine.clone(), newer.clone(), token(3, OTHER, NOW)], &[]).await;

    assert_eq!(ids, [newer.id, mine.id]);
}

#[tokio::test]
async fn excludes_revoked_tokens() {
    let kept = token(1, USER, NOW);
    let revoked = token(2, USER, NOW);

    let ids = listed(&[kept.clone(), revoked.clone()], &[revoked.id]).await;

    assert_eq!(ids, [kept.id]);
}
