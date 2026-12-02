use auth_domain::device_grant::id::DeviceGrantId;
use auth_domain::device_grant::root::{DeviceGrantRoot, DeviceGrantStatus};
use auth_domain::device_grant::root_ops::{StartInput, approve, start};
use auth_domain::device_grant::specification::{with_code_hash, with_user_code};
use auth_domain::ports::repositories::device_grant_repository::DeviceGrantRepository;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::repository_fake::DeviceGrantRepositoryFake;

const ID: DeviceGrantId =
    DeviceGrantId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const USER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

async fn seeded() -> (DeviceGrantRepositoryFake, DeviceGrantRoot) {
    let repo = DeviceGrantRepositoryFake::new();
    let grant = start(StartInput {
        id: ID,
        device_code_hash: "dc-hash".to_owned(),
        user_code: "ABCD-2345".to_owned(),
        now: NOW,
        ttl_seconds: 600,
    });
    repo.insert_one(&grant).await.unwrap();
    (repo, grant)
}

#[tokio::test]
async fn insert_find_one_by_code_hash_and_by_user_code() {
    let (repo, _) = seeded().await;

    let by_hash = repo.find_one(&with_code_hash("dc-hash")).await.unwrap();
    let by_user = repo.find_one(&with_user_code("ABCD-2345")).await.unwrap();
    assert_eq!(by_hash.map(|grant| grant.id), Some(ID));
    assert_eq!(by_user.map(|grant| grant.id), Some(ID));
}

#[tokio::test]
async fn find_one_returns_null_when_absent_absence_is_not_an_error() {
    let repo = DeviceGrantRepositoryFake::new();

    assert_eq!(
        repo.find_one(&with_user_code("ZZZZ-9999")).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn update_persists_approval() {
    let (repo, grant) = seeded().await;

    repo.update_one(&approve(&grant, USER, NOW)).await.unwrap();

    let after = repo
        .find_one(&with_code_hash("dc-hash"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after.status, DeviceGrantStatus::Approved);
    assert_eq!(after.user_id, Some(USER));
}

#[tokio::test]
async fn delete_consumes_the_grant_a_second_delete_fails_not_found() {
    let (repo, _) = seeded().await;

    repo.delete_one(ID).await.unwrap();

    assert_eq!(
        repo.find_one(&with_code_hash("dc-hash")).await.unwrap(),
        None
    );
    assert!(repo.delete_one(ID).await.is_err());
}
