use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use auth_domain::ports::repositories::session_repository::SessionRepository;
use auth_domain::session::errors::{RevokeSessionError, SessionMissingError, SessionNotFound};
use auth_domain::session::id::SessionId;
use auth_domain::session::root::SessionRoot;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};
use time::OffsetDateTime;

/// In-memory `SessionRepository`; mirrors the live soft-revoke and unrevoked-only writes, so a
/// second revoke reads as `SessionNotFound`.
#[derive(Default)]
pub struct SessionRepositoryFake {
    store: Mutex<HashMap<SessionId, SessionRoot>>,
}

impl SessionRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<SessionId, SessionRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn unrevoked(&self, id: SessionId) -> Option<SessionRoot> {
        self.store()
            .get(&id)
            .filter(|session| session.revoked_at.is_none())
            .cloned()
    }
}

#[async_trait]
impl SessionRepository for SessionRepositoryFake {
    async fn insert_one(
        &self,
        session: &SessionRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        self.store().insert(session.id, session.clone());
        Ok(())
    }

    async fn find_one(
        &self,
        spec: &Specification<SessionRoot>,
    ) -> Result<Option<SessionRoot>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|session| spec.is_satisfied_by(session))
            .cloned())
    }

    async fn delete_one(&self, id: SessionId) -> Result<(), Failure<RevokeSessionError>> {
        let session = self
            .unrevoked(id)
            .ok_or_else(|| RevokeSessionError::from(SessionNotFound { session_id: id }))?;
        self.store().insert(
            id,
            SessionRoot {
                revoked_at: Some(OffsetDateTime::now_utc()),
                ..session
            },
        );
        Ok(())
    }

    async fn update_one(&self, session: &SessionRoot) -> Result<(), Failure<SessionMissingError>> {
        let stored = self.unrevoked(session.id).ok_or_else(|| {
            SessionMissingError::from(SessionNotFound {
                session_id: session.id,
            })
        })?;
        self.store().insert(
            session.id,
            SessionRoot {
                expires_at: session.expires_at,
                last_used_at: session.last_used_at,
                ..stored
            },
        );
        Ok(())
    }
}
