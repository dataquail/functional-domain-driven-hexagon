use cqrs::{Message, Read};
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

/// A cross-module contract: four modules' ACL adapters read it, so its shape is published.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindUserRolesQuery {
    pub user_id: UserId,
}

/// Role names are bare strings: the read path trusts the table, and each consumer's adapter
/// narrows to the roles it knows. No roles is an empty list, never a not-found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRolesView {
    pub user_id: UserId,
    pub roles: Vec<String>,
}

impl Message for FindUserRolesQuery {
    type Side = Read;
    const TAG: &'static str = "FindUserRolesQuery";
    type Success = UserRolesView;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::UserId;
    use uuid::Uuid;

    use super::{FindUserRolesQuery, UserRolesView};

    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for FindUserRolesQuery {
        fn samples() -> Vec<Self> {
            vec![Self { user_id: USER }]
        }
    }

    impl Sample for UserRolesView {
        fn samples() -> Vec<Self> {
            vec![
                Self {
                    user_id: USER,
                    roles: Vec::new(),
                },
                Self {
                    user_id: USER,
                    roles: vec!["super_admin".to_owned()],
                },
            ]
        }
    }
}
