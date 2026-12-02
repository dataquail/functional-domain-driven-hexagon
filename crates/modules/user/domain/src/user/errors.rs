use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("UserAlreadyExists: {email}")]
pub struct UserAlreadyExists {
    pub email: String,
}

impl UserAlreadyExists {
    pub const TAG: &'static str = "UserAlreadyExists";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("UserNotFound: {user_id}")]
pub struct UserNotFound {
    pub user_id: UserId,
}

impl UserNotFound {
    pub const TAG: &'static str = "UserNotFound";
}

/// What `insert_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InsertUserError {
    #[error(transparent)]
    UserAlreadyExists(UserAlreadyExists),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<UserAlreadyExists> for InsertUserError {
    fn from(error: UserAlreadyExists) -> Self {
        Self::UserAlreadyExists(error)
    }
}

impl From<PersistenceUnavailable> for InsertUserError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

/// What `update_one` and `delete_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UserMissingError {
    #[error(transparent)]
    UserNotFound(UserNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<UserNotFound> for UserMissingError {
    fn from(error: UserNotFound) -> Self {
        Self::UserNotFound(error)
    }
}

impl From<PersistenceUnavailable> for UserMissingError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}
