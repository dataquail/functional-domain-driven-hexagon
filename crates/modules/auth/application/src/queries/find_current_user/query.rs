use cqrs::{Message, Read};
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

/// Backs `/auth/me`: the caller plus the one authorization fact the client routes on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindCurrentUserQuery {
    pub user_id: UserId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentUserView {
    pub user_id: UserId,
    pub is_super_admin: bool,
}

impl Message for FindCurrentUserQuery {
    type Side = Read;
    const TAG: &'static str = "FindCurrentUserQuery";
    type Success = CurrentUserView;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::UserId;
    use uuid::Uuid;

    use super::{CurrentUserView, FindCurrentUserQuery};

    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for FindCurrentUserQuery {
        fn samples() -> Vec<Self> {
            vec![Self { user_id: USER }]
        }
    }

    impl Sample for CurrentUserView {
        fn samples() -> Vec<Self> {
            [true, false]
                .into_iter()
                .map(|is_super_admin| Self {
                    user_id: USER,
                    is_super_admin,
                })
                .collect()
        }
    }
}
