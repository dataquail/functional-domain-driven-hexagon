use cqrs::{Message, Write};
use kernel::ddd::{PersistenceUnavailable, UserId};
use role_domain::roles::errors::{AlreadyHasRole, CannotPromoteSelf};
use role_domain::roles::role_value_object::RoleValueObject;
use serde::{Deserialize, Serialize};

/// `actor_user_id` is carried explicitly so the bus boundary stays uniform: the endpoint is the
/// one place that turns request context into command input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrantRoleCommand {
    pub user_id: UserId,
    pub role: RoleValueObject,
    pub actor_user_id: UserId,
}

impl Message for GrantRoleCommand {
    type Side = Write;
    const TAG: &'static str = "GrantRoleCommand";
    type Success = ();
    type Failure = GrantRoleError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum GrantRoleError {
    #[error(transparent)]
    AlreadyHasRole(AlreadyHasRole),
    #[error(transparent)]
    CannotPromoteSelf(CannotPromoteSelf),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<AlreadyHasRole> for GrantRoleError {
    fn from(error: AlreadyHasRole) -> Self {
        Self::AlreadyHasRole(error)
    }
}

impl From<CannotPromoteSelf> for GrantRoleError {
    fn from(error: CannotPromoteSelf) -> Self {
        Self::CannotPromoteSelf(error)
    }
}

impl From<PersistenceUnavailable> for GrantRoleError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{PersistenceUnavailable, UserId};
    use role_domain::roles::errors::{AlreadyHasRole, CannotPromoteSelf};
    use role_domain::roles::role_value_object::RoleValueObject;
    use uuid::Uuid;

    use super::{GrantRoleCommand, GrantRoleError};

    const USER: UserId = UserId::new(Uuid::from_u128(1));
    const ACTOR: UserId = UserId::new(Uuid::from_u128(2));

    impl Sample for GrantRoleCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: USER,
                role: RoleValueObject::SuperAdmin,
                actor_user_id: ACTOR,
            }]
        }
    }

    impl Sample for GrantRoleError {
        fn samples() -> Vec<Self> {
            vec![
                AlreadyHasRole {
                    user_id: USER,
                    role: RoleValueObject::SuperAdmin,
                }
                .into(),
                CannotPromoteSelf { user_id: USER }.into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
