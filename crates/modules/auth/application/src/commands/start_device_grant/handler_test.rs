use auth_domain::device_grant::root::DeviceGrantStatus;
use auth_domain::device_grant::root_ops::USER_CODE_ALPHABET;
use auth_domain::device_grant::specification::with_code_hash;
use auth_domain::domain_services::credential_hash::domain_service::credential_hash;
use auth_domain::ports::repositories::device_grant_repository::DeviceGrantRepository;
use auth_infrastructure::repositories::device_grant::repository_fake::DeviceGrantRepositoryFake;
use kernel::testing::{CryptoFake, FixedClock};
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;

use super::command::StartDeviceGrantCommand;
use super::handler::start_device_grant_handler;

fn is_user_code(code: &str) -> bool {
    let (head, tail) = code.split_once('-').unwrap_or_default();
    let valid =
        |part: &str| part.len() == 4 && part.chars().all(|ch| USER_CODE_ALPHABET.contains(ch));
    valid(head) && valid(tail)
}

#[tokio::test]
async fn returns_codes_and_persists_a_pending_grant_keyed_by_the_device_code_hash() {
    let grants = DeviceGrantRepositoryFake::new();
    let (clock, crypto) = (FixedClock::new(), CryptoFake::new());

    let started = start_device_grant_handler(
        &grants,
        &PassThroughUnitOfWork::new(),
        &clock,
        &crypto,
        StartDeviceGrantCommand { ttl_seconds: 600 },
    )
    .await
    .unwrap();

    assert!(!started.device_code.is_empty());
    assert!(is_user_code(&started.user_code), "{}", started.user_code);
    let stored = grants
        .find_one(&with_code_hash(credential_hash(&started.device_code)))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.status, DeviceGrantStatus::Pending);
    assert_eq!(stored.user_id, None);
    assert_eq!(stored.user_code, started.user_code);
}
