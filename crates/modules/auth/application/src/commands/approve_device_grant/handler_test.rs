use auth_domain::device_grant::errors::{DeviceGrantExpired, DeviceGrantNotFound};
use auth_domain::device_grant::root::DeviceGrantStatus;
use auth_domain::device_grant::specification::with_user_code;
use auth_domain::ports::repositories::device_grant_repository::DeviceGrantRepository;
use auth_infrastructure::repositories::device_grant::repository_fake::DeviceGrantRepositoryFake;
use kernel::ddd::UserId;
use kernel::testing::{CryptoFake, FixedClock};
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{ApproveDeviceGrantCommand, ApproveDeviceGrantError};
use super::handler::approve_device_grant_handler;
use crate::commands::start_device_grant::command::{StartDeviceGrantCommand, StartedDeviceGrant};
use crate::commands::start_device_grant::handler::start_device_grant_handler;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

struct Harness {
    grants: DeviceGrantRepositoryFake,
    unit_of_work: PassThroughUnitOfWork,
    clock: FixedClock,
    crypto: CryptoFake,
}

impl Harness {
    fn new() -> Self {
        Self {
            grants: DeviceGrantRepositoryFake::new(),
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
}

#[tokio::test]
async fn binds_a_pending_grant_to_the_approving_user() {
    let harness = Harness::new();
    let started = harness.start(600).await;

    harness.approve(&started.user_code).await.unwrap();

    let grant = harness
        .grants
        .find_one(&with_user_code(started.user_code))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(grant.status, DeviceGrantStatus::Approved);
    assert_eq!(grant.user_id, Some(USER));
}

#[tokio::test]
async fn fails_device_grant_not_found_for_an_unknown_user_code() {
    let harness = Harness::new();

    assert_eq!(
        harness.approve("ZZZZ-9999").await,
        Err(ApproveDeviceGrantError::DeviceGrantNotFound(
            DeviceGrantNotFound {}
        ))
    );
}

#[tokio::test]
async fn fails_device_grant_expired_for_a_lapsed_grant() {
    let harness = Harness::new();
    let started = harness.start(-10).await;

    assert_eq!(
        harness.approve(&started.user_code).await,
        Err(ApproveDeviceGrantError::DeviceGrantExpired(
            DeviceGrantExpired {}
        ))
    );
}
