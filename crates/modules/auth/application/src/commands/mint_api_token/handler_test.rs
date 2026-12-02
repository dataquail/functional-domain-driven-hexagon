use auth_domain::api_token::root_ops::API_TOKEN_PREFIX;
use auth_domain::api_token::specification::with_hash;
use auth_domain::domain_services::credential_hash::domain_service::credential_hash;
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use auth_infrastructure::repositories::api_token::repository_fake::ApiTokenRepositoryFake;
use kernel::ddd::UserId;
use kernel::testing::{CryptoFake, FixedClock};
use pretty_assertions::{assert_eq, assert_ne};
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{MintApiTokenCommand, MintedApiToken};
use super::handler::mint_api_token_handler;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

struct Harness {
    tokens: ApiTokenRepositoryFake,
    unit_of_work: PassThroughUnitOfWork,
    clock: FixedClock,
    crypto: CryptoFake,
}

impl Harness {
    fn new() -> Self {
        Self {
            tokens: ApiTokenRepositoryFake::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
            clock: FixedClock::new(),
            crypto: CryptoFake::new(),
        }
    }

    async fn mint(&self, label: &str, expires_in_days: i64) -> MintedApiToken {
        mint_api_token_handler(
            &self.tokens,
            &self.unit_of_work,
            &self.clock,
            &self.crypto,
            MintApiTokenCommand {
                user_id: USER,
                label: label.to_owned(),
                expires_in_days,
            },
        )
        .await
        .unwrap()
    }
}

#[tokio::test]
async fn returns_a_plaintext_token_once_and_persists_only_its_hash() {
    let harness = Harness::new();

    let MintedApiToken { api_token, token } = harness.mint("ci", 90).await;

    assert!(token.starts_with(&format!("{API_TOKEN_PREFIX}_")));
    assert_eq!(api_token.token_hash, credential_hash(&token));
    assert!(!api_token.token_hash.contains(&token));
    assert!(token.starts_with(&api_token.prefix));
    assert_eq!((api_token.user_id, api_token.label.as_str()), (USER, "ci"));
    assert_eq!(api_token.revoked_at, None);
    assert!(api_token.expires_at.is_some());
    let found = harness
        .tokens
        .find_one(&with_hash(credential_hash(&token)))
        .await
        .unwrap();
    assert_eq!(found.map(|stored| stored.id), Some(api_token.id));
}

#[tokio::test]
async fn mints_distinct_tokens_on_each_call() {
    let harness = Harness::new();

    let a = harness.mint("a", 1).await;
    let b = harness.mint("b", 1).await;

    assert_ne!(a.token, b.token);
    assert_ne!(a.api_token.id, b.api_token.id);
}
