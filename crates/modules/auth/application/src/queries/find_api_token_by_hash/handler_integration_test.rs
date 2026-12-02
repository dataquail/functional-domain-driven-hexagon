use auth_domain::api_token::id::ApiTokenId;
use auth_domain::api_token::root::ApiTokenRoot;
use auth_domain::api_token::root_ops::{MintInput, mint};
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use auth_infrastructure::repositories::api_token::repository_live::ApiTokenRepositoryLive;
use database::Database;
use kernel::ddd::UserId;
use kernel::testing::FixedClock;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::handler::find_api_token_by_hash_handler;
use super::query::{ApiTokenPrincipalView, FindApiTokenByHashError, FindApiTokenByHashQuery};

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const TOKEN: ApiTokenId =
    ApiTokenId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn token(expires_at: OffsetDateTime) -> ApiTokenRoot {
    mint(MintInput {
        id: TOKEN,
        user_id: USER,
        token_hash: "hash-A".to_owned(),
        prefix: "pat_abcd1234".to_owned(),
        label: "ci".to_owned(),
        now: NOW - Duration::days(1),
        expires_at: Some(expires_at),
    })
}

async fn seeded(token: &ApiTokenRoot) -> (Database, ApiTokenRepositoryLive) {
    let database = integration_database(&["auth.api_tokens", "user.users"]).await;
    seed_user(&database, USER.into_uuid(), "tokens@example.com").await;
    let tokens = ApiTokenRepositoryLive::new(database.clone());
    tokens.insert_one(token).await.unwrap();
    (database, tokens)
}

async fn find(
    database: &Database,
    hash: &str,
) -> Result<ApiTokenPrincipalView, FindApiTokenByHashError> {
    find_api_token_by_hash_handler(
        database,
        &FixedClock::at(NOW),
        FindApiTokenByHashQuery {
            token_hash: hash.to_owned(),
        },
    )
    .await
    .map_err(|failure| failure.into_expected().unwrap())
}

#[tokio::test]
async fn returns_an_active_token() {
    let (database, _) = seeded(&token(NOW + Duration::days(90))).await;

    assert_eq!(
        find(&database, "hash-A").await,
        Ok(ApiTokenPrincipalView {
            id: TOKEN,
            user_id: USER
        })
    );
}

#[tokio::test]
async fn fails_api_token_not_found_for_an_unknown_hash() {
    let (database, _) = seeded(&token(NOW + Duration::days(90))).await;

    assert_eq!(
        find(&database, "missing").await,
        Err(FindApiTokenByHashError::ApiTokenNotFound)
    );
}

#[tokio::test]
async fn fails_api_token_revoked_when_the_token_is_revoked() {
    let (database, tokens) = seeded(&token(NOW + Duration::days(90))).await;
    tokens.delete_one(TOKEN).await.unwrap();

    assert_eq!(
        find(&database, "hash-A").await,
        Err(FindApiTokenByHashError::ApiTokenRevoked)
    );
}

#[tokio::test]
async fn fails_api_token_expired_when_past_the_expiry_instant() {
    let (database, _) = seeded(&token(NOW - Duration::seconds(1))).await;

    assert_eq!(
        find(&database, "hash-A").await,
        Err(FindApiTokenByHashError::ApiTokenExpired)
    );
}
