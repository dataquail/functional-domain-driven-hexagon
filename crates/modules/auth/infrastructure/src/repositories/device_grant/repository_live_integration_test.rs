use auth_domain::device_grant::id::DeviceGrantId;
use auth_domain::device_grant::root::{DeviceGrantRoot, DeviceGrantStatus};
use auth_domain::device_grant::root_ops::{StartInput, approve, start};
use auth_domain::device_grant::specification::{with_code_hash, with_user_code};
use auth_domain::ports::repositories::device_grant_repository::DeviceGrantRepository;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::repository_live::DeviceGrantRepositoryLive;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ID: DeviceGrantId =
    DeviceGrantId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn started() -> DeviceGrantRoot {
    start(StartInput {
        id: ID,
        device_code_hash: "dc-hash".to_owned(),
        user_code: "ABCD-2345".to_owned(),
        now: NOW,
        ttl_seconds: 600,
    })
}

async fn repository() -> DeviceGrantRepositoryLive {
    let database = integration_database(&["auth.device_grants", "user.users"]).await;
    seed_user(&database, USER.into_uuid(), "device@example.com").await;
    DeviceGrantRepositoryLive::new(database)
}

#[tokio::test]
async fn insert_find_one_by_code_hash_and_by_user_code_round_trip() {
    let repo = repository().await;
    repo.insert_one(&started()).await.unwrap();

    let by_hash = repo.find_one(&with_code_hash("dc-hash")).await.unwrap();
    let by_user = repo.find_one(&with_user_code("ABCD-2345")).await.unwrap();
    assert_eq!(by_hash, Some(started()));
    let by_user = by_user.unwrap();
    assert_eq!(
        (by_user.status, by_user.user_id),
        (DeviceGrantStatus::Pending, None)
    );
}

#[tokio::test]
async fn update_persists_an_approval_status_user_id_approved_at() {
    let repo = repository().await;
    repo.insert_one(&started()).await.unwrap();

    repo.update_one(&approve(&started(), USER, NOW))
        .await
        .unwrap();

    let after = repo.find_one(&with_code_hash("dc-hash")).await.unwrap();
    assert_eq!(after, Some(approve(&started(), USER, NOW)));
}

#[tokio::test]
async fn delete_consumes_the_grant_a_second_delete_is_not_found() {
    let repo = repository().await;
    repo.insert_one(&started()).await.unwrap();

    repo.delete_one(ID).await.unwrap();

    assert_eq!(
        repo.find_one(&with_code_hash("dc-hash")).await.unwrap(),
        None
    );
    assert!(repo.delete_one(ID).await.is_err());
}
