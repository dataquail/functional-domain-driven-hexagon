use auth_domain::ports::repositories::session_repository::SessionRepository;
use auth_domain::session::id::SessionId;
use auth_domain::session::root::SessionRoot;
use auth_domain::session::root_ops::{CreateInput, create};
use auth_infrastructure::repositories::session::repository_live::SessionRepositoryLive;
use database::Database;
use kernel::ddd::UserId;
use kernel::testing::FixedClock;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::handler::find_session_handler;
use super::query::{FindSessionError, FindSessionQuery, SessionLifecycle, SessionView};

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const SESSION: SessionId =
    SessionId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn session(created_at: OffsetDateTime, ttl_seconds: i64, absolute_ttl_seconds: i64) -> SessionRoot {
    create(CreateInput {
        id: SESSION,
        user_id: USER,
        subject: "identity-sub".to_owned(),
        now: created_at,
        ttl_seconds,
        absolute_ttl_seconds,
    })
}

async fn seeded(session: Option<SessionRoot>) -> Database {
    let database = integration_database(&["auth.sessions", "user.users"]).await;
    seed_user(&database, USER.into_uuid(), "sessions@example.com").await;
    if let Some(session) = session {
        SessionRepositoryLive::new(database.clone())
            .insert_one(&session)
            .await
            .unwrap();
    }
    database
}

async fn find(database: &Database) -> Result<SessionView, FindSessionError> {
    find_session_handler(
        database,
        &FixedClock::at(NOW),
        FindSessionQuery {
            session_id: SESSION,
        },
    )
    .await
    .map_err(|failure| failure.into_expected().unwrap())
}

fn lifecycle() -> SessionLifecycle {
    SessionLifecycle {
        session_id: SESSION,
    }
}

#[tokio::test]
async fn returns_the_session_when_valid() {
    let database = seeded(Some(session(NOW, 3600, 43200))).await;

    assert_eq!(
        find(&database).await,
        Ok(SessionView {
            id: SESSION,
            user_id: USER
        })
    );
}

#[tokio::test]
async fn fails_session_not_found_for_an_unknown_id() {
    let database = seeded(None).await;

    assert_eq!(
        find(&database).await,
        Err(FindSessionError::SessionNotFound(lifecycle()))
    );
}

#[tokio::test]
async fn fails_session_revoked_when_revoked_at_is_set() {
    let database = seeded(Some(session(NOW, 3600, 43200))).await;
    SessionRepositoryLive::new(database.clone())
        .delete_one(SESSION)
        .await
        .unwrap();

    assert_eq!(
        find(&database).await,
        Err(FindSessionError::SessionRevoked(lifecycle()))
    );
}

#[tokio::test]
async fn fails_session_expired_when_expires_at_is_in_the_past() {
    let database = seeded(Some(session(NOW - Duration::hours(2), 3600, 43200))).await;

    assert_eq!(
        find(&database).await,
        Err(FindSessionError::SessionExpired(lifecycle()))
    );
}

#[tokio::test]
async fn fails_session_expired_when_absolute_expires_at_is_in_the_past() {
    let lapsed = SessionRoot {
        expires_at: NOW + Duration::hours(1),
        absolute_expires_at: NOW - Duration::seconds(1),
        ..session(NOW - Duration::hours(12), 3600, 43200)
    };
    let database = seeded(Some(lapsed)).await;

    assert_eq!(
        find(&database).await,
        Err(FindSessionError::SessionExpired(lifecycle()))
    );
}
