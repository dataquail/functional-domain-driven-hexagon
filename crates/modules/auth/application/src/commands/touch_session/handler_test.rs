use async_trait::async_trait;
use auth_domain::ports::repositories::session_repository::SessionRepository;
use auth_domain::session::errors::{RevokeSessionError, SessionMissingError, SessionNotFound};
use auth_domain::session::id::SessionId;
use auth_domain::session::root::SessionRoot;
use auth_domain::session::root_ops::{CreateInput, create};
use auth_domain::session::specification::with_id;
use auth_infrastructure::repositories::session::repository_fake::SessionRepositoryFake;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification, UserId};
use kernel::testing::FixedClock;
use pretty_assertions::assert_eq;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::command::TouchSessionCommand;
use super::handler::touch_session_handler;

const SESSION: SessionId =
    SessionId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const FAR_PAST: OffsetDateTime = datetime!(2000-01-01 0:00 UTC);
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn session(last_used_at: OffsetDateTime) -> SessionRoot {
    create(CreateInput {
        id: SESSION,
        user_id: UserId::new(Uuid::from_u128(0x4444_4444_4444_4444_4444_4444_4444_4444)),
        subject: "identity-sub".to_owned(),
        now: last_used_at,
        ttl_seconds: 3600,
        absolute_ttl_seconds: 43200,
    })
}

/// The fake's reads, with an `update_one` that always fails with the given error.
struct UpdateFailing {
    inner: SessionRepositoryFake,
    error: SessionMissingError,
}

#[async_trait]
impl SessionRepository for UpdateFailing {
    async fn insert_one(
        &self,
        session: &SessionRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        self.inner.insert_one(session).await
    }

    async fn find_one(
        &self,
        spec: &Specification<SessionRoot>,
    ) -> Result<Option<SessionRoot>, Failure<PersistenceUnavailable>> {
        self.inner.find_one(spec).await
    }

    async fn delete_one(&self, id: SessionId) -> Result<(), Failure<RevokeSessionError>> {
        self.inner.delete_one(id).await
    }

    async fn update_one(&self, _: &SessionRoot) -> Result<(), Failure<SessionMissingError>> {
        Err(Failure::Expected(self.error.clone()))
    }
}

async fn touch(sessions: &dyn SessionRepository) {
    touch_session_handler(
        sessions,
        &FixedClock::at(NOW),
        TouchSessionCommand {
            session_id: SESSION,
            ttl_seconds: 3600,
            threshold_seconds: 60,
        },
    )
    .await
    .unwrap();
}

async fn stored(sessions: &dyn SessionRepository) -> SessionRoot {
    sessions.find_one(&with_id(SESSION)).await.unwrap().unwrap()
}

#[tokio::test]
async fn advances_expires_at_and_last_used_at_when_threshold_has_elapsed() {
    let sessions = SessionRepositoryFake::new();
    let seed = session(FAR_PAST);
    sessions.insert_one(&seed).await.unwrap();

    touch(&sessions).await;

    let after = stored(&sessions).await;
    assert!(after.last_used_at > seed.last_used_at);
    assert!(after.expires_at > seed.expires_at);
}

#[tokio::test]
async fn is_a_no_op_when_the_session_was_used_inside_the_throttle_window() {
    let sessions = SessionRepositoryFake::new();
    let seed = session(NOW - Duration::seconds(10));
    sessions.insert_one(&seed).await.unwrap();

    touch(&sessions).await;

    assert_eq!(stored(&sessions).await, seed);
}

#[tokio::test]
async fn does_not_fail_when_the_session_does_not_exist_benign_race() {
    touch(&SessionRepositoryFake::new()).await;
}

#[tokio::test]
async fn does_not_advance_a_revoked_session() {
    let sessions = SessionRepositoryFake::new();
    let seed = session(FAR_PAST);
    sessions.insert_one(&seed).await.unwrap();
    sessions.delete_one(SESSION).await.unwrap();

    touch(&sessions).await;

    let after = stored(&sessions).await;
    assert_eq!(
        (after.expires_at, after.last_used_at),
        (seed.expires_at, seed.last_used_at)
    );
}

async fn failing_update(error: SessionMissingError) -> UpdateFailing {
    let sessions = UpdateFailing {
        inner: SessionRepositoryFake::new(),
        error,
    };
    sessions.insert_one(&session(FAR_PAST)).await.unwrap();
    sessions
}

#[tokio::test]
async fn does_not_fail_when_the_session_is_revoked_between_lookup_and_update_benign_race() {
    let sessions = failing_update(SessionMissingError::SessionNotFound(SessionNotFound {
        session_id: SESSION,
    }))
    .await;

    touch(&sessions).await;
}

#[tokio::test]
async fn does_not_fail_a_request_the_session_check_already_admitted_when_the_store_is_down() {
    let sessions = failing_update(SessionMissingError::PersistenceUnavailable(
        PersistenceUnavailable::new("down"),
    ))
    .await;

    touch(&sessions).await;
}
