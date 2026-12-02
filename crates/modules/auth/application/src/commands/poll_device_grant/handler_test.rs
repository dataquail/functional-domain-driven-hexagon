use auth_domain::api_token::specification::with_hash;
use auth_domain::device_grant::errors::{
    DeviceGrantExpired, DeviceGrantNotFound, DeviceGrantPending,
};
use auth_domain::device_grant::specification::with_code_hash;
use auth_domain::domain_services::credential_hash::domain_service::credential_hash;
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use auth_domain::ports::repositories::device_grant_repository::DeviceGrantRepository;
use auth_infrastructure::repositories::api_token::repository_fake::ApiTokenRepositoryFake;
use auth_infrastructure::repositories::device_grant::repository_fake::DeviceGrantRepositoryFake;
use kernel::ddd::UserId;
use kernel::testing::{CryptoFake, FixedClock};
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{PollDeviceGrantCommand, PollDeviceGrantError};
use super::handler::{PollDeviceGrantDependencies, poll_device_grant_handler};
use crate::commands::approve_device_grant::command::{
    ApproveDeviceGrantCommand, ApproveDeviceGrantError,
};
use crate::commands::approve_device_grant::handler::approve_device_grant_handler;
use crate::commands::mint_api_token::command::MintedApiToken;
use crate::commands::start_device_grant::command::{StartDeviceGrantCommand, StartedDeviceGrant};
use crate::commands::start_device_grant::handler::start_device_grant_handler;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

struct Harness {
    grants: DeviceGrantRepositoryFake,
    tokens: ApiTokenRepositoryFake,
    unit_of_work: PassThroughUnitOfWork,
    clock: FixedClock,
    crypto: CryptoFake,
}

impl Harness {
    fn new() -> Self {
        Self {
            grants: DeviceGrantRepositoryFake::new(),
            tokens: ApiTokenRepositoryFake::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
            clock: FixedClock::new(),
            crypto: CryptoFake::new(),
        }
    }

    async fn start(&self, ttl_seconds: i64) -> StartedDeviceGrant {
        start_device_grant_handler(
            &self.grants,
            &self.unit_of_work,
            &self.clock,
            &self.crypto,
            StartDeviceGrantCommand { ttl_seconds },
        )
        .await
        .unwrap()
    }

    async fn approve(&self, user_code: &str) -> Result<(), ApproveDeviceGrantError> {
        approve_device_grant_handler(
            &self.grants,
            &self.unit_of_work,
            &self.clock,
            ApproveDeviceGrantCommand {
                user_code: user_code.to_owned(),
                user_id: USER,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }

    async fn poll(&self, device_code: &str) -> Result<MintedApiToken, PollDeviceGrantError> {
        poll_device_grant_handler(
            PollDeviceGrantDependencies {
                grants: &self.grants,
                tokens: &self.tokens,
                unit_of_work: &self.unit_of_work,
                clock: &self.clock,
                crypto: &self.crypto,
            },
            PollDeviceGrantCommand {
                device_code: device_code.to_owned(),
                token_expires_in_days: 90,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn fails_device_grant_pending_before_approval() {
    let harness = Harness::new();
    let started = harness.start(600).await;

    assert_eq!(
        harness.poll(&started.device_code).await,
        Err(PollDeviceGrantError::DeviceGrantPending(
            DeviceGrantPending {}
        ))
    );
}

#[tokio::test]
async fn mints_a_token_on_approval_and_consumes_the_grant_single_use() {
    let harness = Harness::new();
    let started = harness.start(600).await;
    harness.approve(&started.user_code).await.unwrap();

    let MintedApiToken { api_token, token } = harness.poll(&started.device_code).await.unwrap();

    assert!(token.starts_with("pat_"));
    assert_eq!(api_token.user_id, USER);
    let found = harness
        .tokens
        .find_one(&with_hash(credential_hash(&token)))
        .await
        .unwrap();
    assert_eq!(found.map(|stored| stored.id), Some(api_token.id));
    let consumed = harness
        .grants
        .find_one(&with_code_hash(credential_hash(&started.device_code)))
        .await
        .unwrap();
    assert_eq!(consumed, None);
    assert_eq!(
        harness.poll(&started.device_code).await,
        Err(PollDeviceGrantError::DeviceGrantNotFound(
            DeviceGrantNotFound {}
        ))
    );
}

#[tokio::test]
async fn fails_device_grant_expired_for_a_lapsed_grant() {
    let harness = Harness::new();
    let started = harness.start(-10).await;

    assert_eq!(
        harness.poll(&started.device_code).await,
        Err(PollDeviceGrantError::DeviceGrantExpired(
            DeviceGrantExpired {}
        ))
    );
}

#[tokio::test]
async fn fails_device_grant_not_found_for_an_unknown_device_code() {
    let harness = Harness::new();

    assert_eq!(
        harness.poll("bogus").await,
        Err(PollDeviceGrantError::DeviceGrantNotFound(
            DeviceGrantNotFound {}
        ))
    );
}
