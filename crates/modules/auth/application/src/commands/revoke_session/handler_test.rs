use async_trait::async_trait;
use auth_domain::ports::repositories::session_repository::SessionRepository;
use auth_domain::session::errors::{RevokeSessionError, SessionMissingError, SessionRevoked};
use auth_domain::session::id::SessionId;
use auth_domain::session::root::SessionRoot;
use auth_domain::session::root_ops::{CreateInput, create};
use auth_domain::session::specification::with_id;
use auth_infrastructure::repositories::session::repository_fake::SessionRepositoryFake;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification, UserId};
use time::macros::datetime;
use uuid::Uuid;

use super::command::RevokeSessionCommand;
use super::handler::revoke_session_handler;

const SESSION: SessionId =
    SessionId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));

/// A session store whose `delete_one` always fails with the given error.
struct DeleteFailing(RevokeSessionError);

#[async_trait]
impl SessionRepository for DeleteFailing {
    async fn insert_one(&self, _: &SessionRoot) -> Result<(), Failure<PersistenceUnavailable>> {
        Ok(())
    }

    async fn find_one(
        &self,
        _: &Specification<SessionRoot>,
    ) -> Result<Option<SessionRoot>, Failure<PersistenceUnavailable>> {
        Ok(None)
    }

    async fn delete_one(&self, _: SessionId) -> Result<(), Failure<RevokeSessionError>> {
        Err(Failure::Expected(self.0.clone()))
    }

    async fn update_one(&self, _: &SessionRoot) -> Result<(), Failure<SessionMissingError>> {
        Ok(())
    }
}

async fn seeded() -> SessionRepositoryFake {
    let sessions = SessionRepositoryFake::new();
    sessions
        .insert_one(&create(CreateInput {
            id: SESSION,
            user_id: UserId::new(Uuid::from_u128(0x4444_4444_4444_4444_4444_4444_4444_4444)),
            subject: "identity-sub".to_owned(),
            now: datetime!(2025-01-01 0:00 UTC),
            ttl_seconds: 3600,
            absolute_ttl_seconds: 43200,
        }))
        .await
        .unwrap();
    sessions
}

fn revoke() -> RevokeSessionCommand {
    RevokeSessionCommand {
        session_id: SESSION,
    }
}

#[tokio::test]
async fn revokes_an_active_session() {
    let sessions = seeded().await;

    revoke_session_handler(&sessions, revoke()).await.unwrap();

    let found = sessions.find_one(&with_id(SESSION)).await.unwrap().unwrap();
    assert!(found.revoked_at.is_some());
}

#[tokio::test]
async fn is_idempotent_on_a_missing_session_no_error() {
    revoke_session_handler(&SessionRepositoryFake::new(), revoke())
        .await
        .unwrap();
}

#[tokio::test]
async fn is_idempotent_on_an_already_revoked_session() {
    let sessions = seeded().await;

    revoke_session_handler(&sessions, revoke()).await.unwrap();
    revoke_session_handler(&sessions, revoke()).await.unwrap();
}

#[tokio::test]
async fn succeeds_when_the_repository_reports_the_session_already_revoked() {
    let sessions = DeleteFailing(RevokeSessionError::SessionRevoked(SessionRevoked {
        session_id: SESSION,
    }));

    revoke_session_handler(&sessions, revoke()).await.unwrap();
}

#[tokio::test]
async fn succeeds_through_a_persistence_outage_signing_out_never_fails_the_caller() {
    let sessions = DeleteFailing(RevokeSessionError::PersistenceUnavailable(
        PersistenceUnavailable::new("down"),
    ));

    revoke_session_handler(&sessions, revoke()).await.unwrap();
}
