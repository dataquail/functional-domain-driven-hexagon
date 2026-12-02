use cqrs::{Message, Write};
use kernel::ddd::{PersistenceUnavailable, UserId};
use role_domain::roles::errors::DoesNotHaveRole;
use role_domain::roles::role_value_object::RoleValueObject;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokeRoleCommand {
    pub user_id: UserId,
    pub role: RoleValueObject,
}

impl Message for RevokeRoleCommand {
    type Side = Write;
    const TAG: &'static str = "RevokeRoleCommand";
    type Success = ();
    type Failure = RevokeRoleError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum RevokeRoleError {
    #[error(transparent)]
    DoesNotHaveRole(DoesNotHaveRole),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<DoesNotHaveRole> for RevokeRoleError {
    fn from(error: DoesNotHaveRole) -> Self {
        Self::DoesNotHaveRole(error)
    }
}

impl From<PersistenceUnavailable> for RevokeRoleError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{PersistenceUnavailable, UserId};
    use role_domain::roles::errors::DoesNotHaveRole;
    use role_domain::roles::role_value_object::RoleValueObject;
    use uuid::Uuid;

    use super::{RevokeRoleCommand, RevokeRoleError};

    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for RevokeRoleCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: USER,
                role: RoleValueObject::SuperAdmin,
            }]
        }
    }

    impl Sample for RevokeRoleError {
        fn samples() -> Vec<Self> {
            vec![
                DoesNotHaveRole {
                    user_id: USER,
                    role: RoleValueObject::SuperAdmin,
                }
                .into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
