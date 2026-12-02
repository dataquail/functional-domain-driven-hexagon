use cqrs::{Message, Write};
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};
use user_domain::user::errors::{UserMissingError, UserNotFound};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteUserCommand {
    pub user_id: UserId,
}

impl Message for DeleteUserCommand {
    type Side = Write;
    const TAG: &'static str = "DeleteUserCommand";
    type Success = ();
    type Failure = DeleteUserError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum DeleteUserError {
    #[error(transparent)]
    UserNotFound(UserNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<UserMissingError> for DeleteUserError {
    fn from(error: UserMissingError) -> Self {
        match error {
            UserMissingError::UserNotFound(missing) => Self::UserNotFound(missing),
            UserMissingError::PersistenceUnavailable(down) => Self::PersistenceUnavailable(down),
        }
    }
}

impl From<UserNotFound> for DeleteUserError {
    fn from(error: UserNotFound) -> Self {
        Self::UserNotFound(error)
    }
}

impl From<PersistenceUnavailable> for DeleteUserError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{PersistenceUnavailable, UserId};
    use user_domain::user::errors::UserNotFound;
    use uuid::Uuid;

    use super::{DeleteUserCommand, DeleteUserError};

    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for DeleteUserCommand {
        fn samples() -> Vec<Self> {
            vec![Self { user_id: USER }]
        }
    }

    impl Sample for DeleteUserError {
        fn samples() -> Vec<Self> {
            vec![
                UserNotFound { user_id: USER }.into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
