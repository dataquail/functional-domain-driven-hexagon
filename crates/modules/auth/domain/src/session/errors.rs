use kernel::ddd::PersistenceUnavailable;
use serde::{Deserialize, Serialize};

use super::id::SessionId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("SessionNotFound: {session_id}")]
pub struct SessionNotFound {
    pub session_id: SessionId,
}

impl SessionNotFound {
    pub const TAG: &'static str = "SessionNotFound";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("SessionRevoked: {session_id}")]
pub struct SessionRevoked {
    pub session_id: SessionId,
}

impl SessionRevoked {
    pub const TAG: &'static str = "SessionRevoked";
}

/// What `update_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SessionMissingError {
    #[error(transparent)]
    SessionNotFound(SessionNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<SessionNotFound> for SessionMissingError {
    fn from(error: SessionNotFound) -> Self {
        Self::SessionNotFound(error)
    }
}

impl From<PersistenceUnavailable> for SessionMissingError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

/// What `delete_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RevokeSessionError {
    #[error(transparent)]
    SessionNotFound(SessionNotFound),
    #[error(transparent)]
    SessionRevoked(SessionRevoked),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<SessionNotFound> for RevokeSessionError {
    fn from(error: SessionNotFound) -> Self {
        Self::SessionNotFound(error)
    }
}

impl From<SessionRevoked> for RevokeSessionError {
    fn from(error: SessionRevoked) -> Self {
        Self::SessionRevoked(error)
    }
}

impl From<PersistenceUnavailable> for RevokeSessionError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}
