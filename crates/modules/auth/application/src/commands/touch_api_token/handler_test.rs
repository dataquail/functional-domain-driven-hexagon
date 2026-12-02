use async_trait::async_trait;
use auth_domain::api_token::errors::{ApiTokenMissingError, ApiTokenNotFound};
use auth_domain::api_token::id::ApiTokenId;
use auth_domain::api_token::root::ApiTokenRoot;
use auth_domain::api_token::root_ops::{MintInput, mint};
use auth_domain::api_token::specification::with_id;
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use auth_infrastructure::repositories::api_token::repository_fake::ApiTokenRepositoryFake;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification, UserId};
use kernel::testing::FixedClock;
use pretty_assertions::assert_eq;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::command::TouchApiTokenCommand;
use super::handler::touch_api_token_handler;

const TOKEN: ApiTokenId =
    ApiTokenId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const FAR_PAST: OffsetDateTime = datetime!(2000-01-01 0:00 UTC);
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn token(last_used_at: OffsetDateTime) -> ApiTokenRoot {
    mint(MintInput {
        id: TOKEN,
        user_id: UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222)),
        token_hash: "hash".to_owned(),
        prefix: "pat_abcd1234".to_owned(),
        label: "ci".to_owned(),
        now: last_used_at,
        expires_at: Some(last_used_at + Duration::days(90)),
    })
}

/// The fake's reads, with an `update_one` that always fails with the given error.
struct UpdateFailing {
    inner: ApiTokenRepositoryFake,
    error: ApiTokenMissingError,
}

#[async_trait]
impl ApiTokenRepository for UpdateFailing {
    async fn insert_one(
        &self,
        token: &ApiTokenRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        self.inner.insert_one(token).await
    }

    async fn find_one(
        &self,
        spec: &Specification<ApiTokenRoot>,
    ) -> Result<Option<ApiTokenRoot>, Failure<PersistenceUnavailable>> {
        self.inner.find_one(spec).await
    }

    async fn find_many(
        &self,
        spec: &Specification<ApiTokenRoot>,
    ) -> Result<Vec<ApiTokenRoot>, Failure<PersistenceUnavailable>> {
        self.inner.find_many(spec).await
    }

    async fn delete_one(&self, id: ApiTokenId) -> Result<(), Failure<ApiTokenMissingError>> {
        self.inner.delete_one(id).await
    }

    async fn update_one(&self, _: &ApiTokenRoot) -> Result<(), Failure<ApiTokenMissingError>> {
        Err(Failure::Expected(self.error.clone()))
    }
}

async fn touch(tokens: &dyn ApiTokenRepository, threshold_seconds: i64) {
    touch_api_token_handler(
        tokens,
        &FixedClock::at(NOW),
        TouchApiTokenCommand {
            api_token_id: TOKEN,
            threshold_seconds,
        },
    )
    .await
    .unwrap();
}

async fn stored(tokens: &dyn ApiTokenRepository) -> ApiTokenRoot {
    tokens.find_one(&with_id(TOKEN)).await.unwrap().unwrap()
}

#[tokio::test]
async fn stamps_last_used_at_once_the_throttle_window_has_elapsed() {
    let tokens = ApiTokenRepositoryFake::new();
    let before = token(FAR_PAST);
    tokens.insert_one(&before).await.unwrap();

    touch(&tokens, 60).await;

    let after = stored(&tokens).await;
    assert!(after.last_used_at > before.last_used_at);
    assert_eq!(after.expires_at, before.expires_at);
}

#[tokio::test]
async fn skips_the_write_while_within_the_throttle_window() {
    let tokens = ApiTokenRepositoryFake::new();
    let before = token(NOW);
    tokens.insert_one(&before).await.unwrap();

    touch(&tokens, 3600).await;

    assert_eq!(stored(&tokens).await.last_used_at, before.last_used_at);
}

#[tokio::test]
async fn is_a_no_op_on_a_missing_token_error_channel_is_never() {
    touch(&ApiTokenRepositoryFake::new(), 60).await;
}

async fn failing_update(error: ApiTokenMissingError) -> UpdateFailing {
    let tokens = UpdateFailing {
        inner: ApiTokenRepositoryFake::new(),
        error,
    };
    tokens.insert_one(&token(FAR_PAST)).await.unwrap();
    tokens
}

#[tokio::test]
async fn does_not_fail_when_the_token_is_revoked_between_lookup_and_update_benign_race() {
    let tokens = failing_update(ApiTokenMissingError::ApiTokenNotFound(ApiTokenNotFound {})).await;

    touch(&tokens, 60).await;
}

#[tokio::test]
async fn does_not_fail_a_request_the_bearer_check_already_admitted_when_the_store_is_down() {
    let tokens = failing_update(ApiTokenMissingError::PersistenceUnavailable(
        PersistenceUnavailable::new("down"),
    ))
    .await;

    touch(&tokens, 60).await;
}
