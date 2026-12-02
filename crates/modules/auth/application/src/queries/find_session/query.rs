use auth_domain::session::id::SessionId;
use cqrs::{Message, Read};
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindSessionQuery {
    pub session_id: SessionId,
}

/// The principal ids the authentication middleware needs, nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub id: SessionId,
    pub user_id: UserId,
}

impl Message for FindSessionQuery {
    type Side = Read;
    const TAG: &'static str = "FindSessionQuery";
    type Success = SessionView;
    type Failure = FindSessionError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("{session_id}")]
pub struct SessionLifecycle {
    pub session_id: SessionId,
}

/// Read-side lifecycle outcomes, query-owned. The middleware answers all three with a 401; the
/// distinct tags are for observability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum FindSessionError {
    #[error("SessionNotFound: {0}")]
    SessionNotFound(SessionLifecycle),
    #[error("SessionExpired: {0}")]
    SessionExpired(SessionLifecycle),
    #[error("SessionRevoked: {0}")]
    SessionRevoked(SessionLifecycle),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<PersistenceUnavailable> for FindSessionError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use auth_domain::session::id::SessionId;
    use cqrs::testing::Sample;
    use kernel::ddd::{PersistenceUnavailable, UserId};
    use uuid::Uuid;

    use super::{FindSessionError, FindSessionQuery, SessionLifecycle, SessionView};

    const SESSION: SessionId = SessionId::new(Uuid::from_u128(1));

    impl Sample for FindSessionQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                session_id: SESSION,
            }]
        }
    }

    impl Sample for SessionView {
        fn samples() -> Vec<Self> {
            vec![Self {
                id: SESSION,
                user_id: UserId::new(Uuid::from_u128(2)),
            }]
        }
    }

    impl Sample for FindSessionError {
        fn samples() -> Vec<Self> {
            let lifecycle = SessionLifecycle {
                session_id: SESSION,
            };
            vec![
                Self::SessionNotFound(lifecycle.clone()),
                Self::SessionExpired(lifecycle.clone()),
                Self::SessionRevoked(lifecycle),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
