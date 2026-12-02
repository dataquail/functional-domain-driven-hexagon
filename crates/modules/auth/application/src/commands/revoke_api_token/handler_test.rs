use auth_domain::api_token::errors::ApiTokenNotFound;
use auth_domain::api_token::id::ApiTokenId;
use auth_domain::api_token::specification::with_id;
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use auth_infrastructure::repositories::api_token::repository_fake::ApiTokenRepositoryFake;
use kernel::ddd::UserId;
use kernel::testing::{CryptoFake, FixedClock};
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{RevokeApiTokenCommand, RevokeApiTokenError};
use super::handler::revoke_api_token_handler;
use crate::commands::mint_api_token::command::MintApiTokenCommand;
use crate::commands::mint_api_token::handler::mint_api_token_handler;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const OTHER_USER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

struct Harness {
    tokens: ApiTokenRepositoryFake,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new() -> Self {
        Self {
            tokens: ApiTokenRepositoryFake::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn mint(&self, owner: UserId) -> ApiTokenId {
        let command = MintApiTokenCommand {
            user_id: owner,
            label: "ci".to_owned(),
            expires_in_days: 90,
        };
        let (clock, crypto) = (FixedClock::new(), CryptoFake::new());
        mint_api_token_handler(&self.tokens, &self.unit_of_work, &clock, &crypto, command)
            .await
            .unwrap()
            .api_token
            .id
    }

    async fn revoke(&self, api_token_id: ApiTokenId) -> Result<(), RevokeApiTokenError> {
        let command = RevokeApiTokenCommand {
            api_token_id,
            user_id: USER,
        };
        revoke_api_token_handler(&self.tokens, &self.unit_of_work, command)
            .await
            .map_err(|failure| failure.into_expected().unwrap())
    }

    async fn revoked(&self, id: ApiTokenId) -> bool {
        let found = self.tokens.find_one(&with_id(id)).await.unwrap().unwrap();
        found.revoked_at.is_some()
    }
}

#[tokio::test]
async fn revokes_the_callers_own_token() {
    let harness = Harness::new();
    let id = harness.mint(USER).await;

    harness.revoke(id).await.unwrap();

    assert!(harness.revoked(id).await);
}

#[tokio::test]
async fn refuses_as_not_found_to_revoke_another_users_token_leaving_it_active() {
    let harness = Harness::new();
    let id = harness.mint(OTHER_USER).await;

    assert_eq!(
        harness.revoke(id).await,
        Err(RevokeApiTokenError::ApiTokenNotFound(ApiTokenNotFound {}))
    );
    assert!(!harness.revoked(id).await);
}

#[tokio::test]
async fn fails_api_token_not_found_for_an_unknown_id() {
    let harness = Harness::new();
    let unknown = ApiTokenId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));

    assert_eq!(
        harness.revoke(unknown).await,
        Err(RevokeApiTokenError::ApiTokenNotFound(ApiTokenNotFound {}))
    );
}
