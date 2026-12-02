//! This application's half of `authz` (`authz.ts`): who asks, what a check may fail with, what
//! a denial and a missing resource are, and the verbs. Policies in application crates name
//! these; the HTTP edge maps `Forbidden` to 403, `ResourceNotFound` to 404, and a check's
//! failure to 503 when the store is down or an empty 500 when its lookup died.

use crate::ddd::{Failure, PersistenceUnavailable, UserId};
use crate::ports::actions::Action;

/// The authenticated caller. A bearer caller has no browser session: its token id stands in as
/// `session_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentUser {
    pub session_id: String,
    pub user_id: UserId,
}

/// A check said no. `message` reads `Not permitted: <resource>.<action>`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Forbidden: {message}")]
pub struct Forbidden {
    pub message: String,
}

/// A scoped resource's resolver found nothing under the id.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("NotFound: {message}")]
pub struct ResourceNotFound {
    pub message: String,
}

impl ResourceNotFound {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

pub struct AppAuthz;

impl authz::AuthzConfig for AppAuthz {
    type Caller = CurrentUser;
    type CheckFailure = Failure<PersistenceUnavailable>;
    type ResourceMissing = ResourceNotFound;
    type Denied = Forbidden;
    type Action = Action;

    fn forbidden(message: String) -> Forbidden {
        Forbidden { message }
    }
}

pub type HasPermissions = authz::HasPermissions<AppAuthz>;
