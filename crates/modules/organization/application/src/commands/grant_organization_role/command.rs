use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use organization_domain::organization_roles::errors::{
    AlreadyHasOrganizationRole, CannotPromoteSelfInOrganization,
};
pub use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject;
use serde::{Deserialize, Serialize};

/// Grants a member an organization role. An actor never changes their own role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrantOrganizationRoleCommand {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
    pub role: OrganizationRoleValueObject,
    pub actor_user_id: UserId,
}

impl Message for GrantOrganizationRoleCommand {
    type Side = Write;
    const TAG: &'static str = "GrantOrganizationRoleCommand";
    type Success = ();
    type Failure = GrantOrganizationRoleError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum GrantOrganizationRoleError {
    #[error(transparent)]
    AlreadyHasOrganizationRole(AlreadyHasOrganizationRole),
    #[error(transparent)]
    CannotPromoteSelfInOrganization(CannotPromoteSelfInOrganization),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<AlreadyHasOrganizationRole> for GrantOrganizationRoleError {
    fn from(error: AlreadyHasOrganizationRole) -> Self {
        Self::AlreadyHasOrganizationRole(error)
    }
}

impl From<CannotPromoteSelfInOrganization> for GrantOrganizationRoleError {
    fn from(error: CannotPromoteSelfInOrganization) -> Self {
        Self::CannotPromoteSelfInOrganization(error)
    }
}

impl From<PersistenceUnavailable> for GrantOrganizationRoleError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
    use organization_domain::organization_roles::errors::{
        AlreadyHasOrganizationRole, CannotPromoteSelfInOrganization,
    };
    use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject;
    use uuid::Uuid;

    use super::{GrantOrganizationRoleCommand, GrantOrganizationRoleError};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));
    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for GrantOrganizationRoleCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: USER,
                organization_id: ORGANIZATION,
                role: OrganizationRoleValueObject::Admin,
                actor_user_id: USER,
            }]
        }
    }

    impl Sample for GrantOrganizationRoleError {
        fn samples() -> Vec<Self> {
            vec![
                AlreadyHasOrganizationRole {
                    user_id: USER,
                    organization_id: ORGANIZATION,
                    role: OrganizationRoleValueObject::Admin,
                }
                .into(),
                CannotPromoteSelfInOrganization {
                    user_id: USER,
                    organization_id: ORGANIZATION,
                }
                .into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
