use cqrs::{Message, Write};
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};
use user_domain::user::errors::{InsertUserError, UserAlreadyExists};

/// The address fields serve both the address-collecting endpoint and sign-in provisioning, which
/// has only an email: supply all three or none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserCommand {
    pub email: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postal_code: Option<String>,
}

/// The new user's id, on the wire as the bare id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CreatedUserId(pub UserId);

impl Message for CreateUserCommand {
    type Side = Write;
    const TAG: &'static str = "CreateUserCommand";
    type Success = CreatedUserId;
    type Failure = CreateUserError;
}

/// `UserAlreadyExists` is published: a module provisioning through this command translates it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum CreateUserError {
    #[error(transparent)]
    UserAlreadyExists(UserAlreadyExists),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<InsertUserError> for CreateUserError {
    fn from(error: InsertUserError) -> Self {
        match error {
            InsertUserError::UserAlreadyExists(exists) => Self::UserAlreadyExists(exists),
            InsertUserError::PersistenceUnavailable(down) => Self::PersistenceUnavailable(down),
        }
    }
}

impl From<PersistenceUnavailable> for CreateUserError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{PersistenceUnavailable, UserId};
    use user_domain::user::errors::UserAlreadyExists;
    use uuid::Uuid;

    use super::{CreateUserCommand, CreateUserError, CreatedUserId};

    impl Sample for CreateUserCommand {
        fn samples() -> Vec<Self> {
            vec![
                Self {
                    email: "alice@example.com".to_owned(),
                    country: Some("USA".to_owned()),
                    street: Some("123 Main St".to_owned()),
                    postal_code: Some("12345".to_owned()),
                },
                Self {
                    email: "jit@example.com".to_owned(),
                    country: None,
                    street: None,
                    postal_code: None,
                },
            ]
        }
    }

    impl Sample for CreatedUserId {
        fn samples() -> Vec<Self> {
            vec![Self(UserId::new(Uuid::from_u128(1)))]
        }
    }

    impl Sample for CreateUserError {
        fn samples() -> Vec<Self> {
            vec![
                Self::UserAlreadyExists(UserAlreadyExists {
                    email: "alice@example.com".to_owned(),
                }),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
