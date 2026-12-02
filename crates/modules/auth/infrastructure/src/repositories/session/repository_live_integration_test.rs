use auth_domain::ports::repositories::session_repository::SessionRepository;
use auth_domain::session::errors::{RevokeSessionError, SessionMissingError, SessionNotFound};
use auth_domain::session::id::SessionId;
use auth_domain::session::root::SessionRoot;
use auth_domain::session::root_ops::{CreateInput, create, touch};
use auth_domain::session::specification::with_id;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::repository_live::SessionRepositoryLive;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ID: SessionId = SessionId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const MISSING: SessionId =
    SessionId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn session() -> SessionRoot {
    create(CreateInput {
        id: ID,
        user_id: USER,
        subject: "subject-1".to_owned(),
        now: NOW,
        ttl_seconds: 3600,
        absolute_ttl_seconds: 43200,
    })
}

async fn repository() -> SessionRepositoryLive {
    let database = integration_database(&["auth.sessions", "user.users"]).await;
    seed_user(&database, USER.into_uuid(), "sessions@example.com").await;
    let repo = SessionRepositoryLive::new(database);
    repo.insert_one(&session()).await.unwrap();
    repo
}

#[tokio::test]
async fn insert_find_one_with_id_round_trips_a_session_through_the_db() {
    let repo = repository().await;

    assert_eq!(repo.find_one(&with_id(ID)).await.unwrap(), Some(session()));
}

#[tokio::test]
async fn find_one_returns_null_for_an_unknown_id_absence_is_not_an_error() {
    let repo = repository().await;

    assert_eq!(repo.find_one(&with_id(MISSING)).await.unwrap(), None);
}

#[tokio::test]
async fn revoke_marks_revoked_at_and_a_second_revoke_is_reported_as_not_found() {
    let repo = repository().await;

    repo.delete_one(ID).await.unwrap();

    let found = repo.find_one(&with_id(ID)).await.unwrap().unwrap();
    assert!(found.revoked_at.is_some());
    assert_eq!(
        repo.delete_one(ID)
            .await
            .map_err(|failure| failure.into_expected().ok()),
        Err(Some(RevokeSessionError::from(SessionNotFound {
            session_id: ID
        })))
    );
}

#[tokio::test]
async fn update_persists_expires_at_and_last_used_at_for_an_unrevoked_session() {
    let repo = repository().await;
    let touched = touch(&session(), NOW + Duration::minutes(30), 3600);

    repo.update_one(&touched).await.unwrap();

    assert_eq!(repo.find_one(&with_id(ID)).await.unwrap(), Some(touched));
}

#[tokio::test]
async fn update_fails_session_not_found_when_the_row_is_revoked() {
    let repo = repository().await;
    repo.delete_one(ID).await.unwrap();

    assert_eq!(
        repo.update_one(&touch(&session(), NOW, 3600))
            .await
            .map_err(|failure| failure.into_expected().ok()),
        Err(Some(SessionMissingError::from(SessionNotFound {
            session_id: ID
        })))
    );
}
