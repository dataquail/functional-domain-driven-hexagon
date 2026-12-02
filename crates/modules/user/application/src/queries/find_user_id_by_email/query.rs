use cqrs::{Message, Read};
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindUserIdByEmailQuery {
    pub email: String,
}

/// The id registered under the email, or `null`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UserIdByEmail(pub Option<UserId>);

impl Message for FindUserIdByEmailQuery {
    type Side = Read;
    const TAG: &'static str = "FindUserIdByEmailQuery";
    type Success = UserIdByEmail;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::UserId;
    use uuid::Uuid;

    use super::{FindUserIdByEmailQuery, UserIdByEmail};

    impl Sample for FindUserIdByEmailQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                email: "ada@example.com".to_owned(),
            }]
        }
    }

    impl Sample for UserIdByEmail {
        fn samples() -> Vec<Self> {
            vec![Self(None), Self(Some(UserId::new(Uuid::from_u128(1))))]
        }
    }
}
