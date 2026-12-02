use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

use crate::session::errors::{RevokeSessionError, SessionMissingError};
use crate::session::id::SessionId;
use crate::session::root::SessionRoot;

/// `delete_one` soft-revokes; `update_one` and `delete_one` see unrevoked sessions only, so a
/// revoked one reads as `SessionNotFound`. `update_one` writes the sliding fields alone.
#[async_trait]
pub trait SessionRepository: Send + Sync + 'static {
    async fn insert_one(
        &self,
        session: &SessionRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>>;

    async fn find_one(
        &self,
        spec: &Specification<SessionRoot>,
    ) -> Result<Option<SessionRoot>, Failure<PersistenceUnavailable>>;

    async fn delete_one(&self, id: SessionId) -> Result<(), Failure<RevokeSessionError>>;

    async fn update_one(&self, session: &SessionRoot) -> Result<(), Failure<SessionMissingError>>;
}
