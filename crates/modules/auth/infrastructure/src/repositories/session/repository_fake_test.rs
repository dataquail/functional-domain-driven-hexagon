use auth_domain::ports::repositories::session_repository::SessionRepository;
use auth_domain::session::errors::{RevokeSessionError, SessionMissingError, SessionNotFound};
use auth_domain::session::id::SessionId;
use auth_domain::session::root::SessionRoot;
use auth_domain::session::root_ops::{CreateInput, create, touch};
use auth_domain::session::specification::with_id;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::repository_fake::SessionRepositoryFake;

const ID_A: SessionId = SessionId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ID_MISSING: SessionId =
    SessionId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));
const USER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn session(id: SessionId) -> SessionRoot {
    create(CreateInput {
        id,
        user_id: USER,
        subject: "subject-1".to_owned(),
        now: NOW,
        ttl_seconds: 3600,
        absolute_ttl_seconds: 43200,
    })
}

fn not_found(id: SessionId) -> SessionNotFound {
    SessionNotFound { session_id: id }
}

async fn seeded() -> SessionRepositoryFake {
    let repo = SessionRepositoryFake::new();
    repo.insert_one(&session(ID_A)).await.unwrap();
    repo
}

#[tokio::test]
async fn insert_find_one_with_id_round_trip() {
    let repo = seeded().await;

    assert_eq!(
        repo.find_one(&with_id(ID_A)).await.unwrap(),
        Some(session(ID_A))
    );
}

#[tokio::test]
async fn find_one_returns_null_for_an_unknown_id_absence_is_not_an_error() {
    let repo = SessionRepositoryFake::new();

    assert_eq!(repo.find_one(&with_id(ID_MISSING)).await.unwrap(), None);
}

#[tokio::test]
async fn delete_marks_the_session_as_revoked_soft_delete() {
    let repo = seeded().await;

    repo.delete_one(ID_A).await.unwrap();

    let found = repo.find_one(&with_id(ID_A)).await.unwrap().unwrap();
    assert!(found.revoked_at.is_some());
}

#[tokio::test]
async fn delete_fails_session_not_found_on_a_missing_id() {
    let repo = SessionRepositoryFake::new();

    assert_eq!(
        repo.delete_one(ID_MISSING)
            .await
            .map_err(|failure| failure.into_expected().ok()),
        Err(Some(RevokeSessionError::from(not_found(ID_MISSING))))
    );
}

#[tokio::test]
async fn delete_a_second_delete_on_the_same_row_fails_not_found_matches_live_impl() {
    let repo = seeded().await;
    repo.delete_one(ID_A).await.unwrap();

    assert_eq!(
        repo.delete_one(ID_A)
            .await
            .map_err(|failure| failure.into_expected().ok()),
        Err(Some(RevokeSessionError::from(not_found(ID_A))))
    );
}

#[tokio::test]
async fn update_advances_expires_at_and_last_used_at_for_an_unrevoked_session() {
    let repo = seeded().await;
    let later = NOW + Duration::minutes(30);
    let touched = touch(&session(ID_A), later, 3600);

    repo.update_one(&touched).await.unwrap();

    assert_eq!(repo.find_one(&with_id(ID_A)).await.unwrap(), Some(touched));
}

#[tokio::test]
async fn update_fails_session_not_found_on_a_missing_id() {
    let repo = SessionRepositoryFake::new();

    assert_eq!(
        repo.update_one(&session(ID_MISSING))
            .await
            .map_err(|failure| failure.into_expected().ok()),
        Err(Some(SessionMissingError::from(not_found(ID_MISSING))))
    );
}

#[tokio::test]
async fn update_fails_session_not_found_when_the_session_is_already_revoked() {
    let repo = seeded().await;
    repo.delete_one(ID_A).await.unwrap();

    assert_eq!(
        repo.update_one(&touch(&session(ID_A), NOW, 3600))
            .await
            .map_err(|failure| failure.into_expected().ok()),
        Err(Some(SessionMissingError::from(not_found(ID_A))))
    );
}
