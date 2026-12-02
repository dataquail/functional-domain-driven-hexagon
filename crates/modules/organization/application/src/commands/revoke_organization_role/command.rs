use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use organization_domain::organization_roles::errors::DoesNotHaveOrganizationRole;
pub use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject;
use serde::{Deserialize, Serialize};

/// Revokes an organization role from a member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokeOrganizationRoleCommand {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
    pub role: OrganizationRoleValueObject,
}

impl Message for RevokeOrganizationRoleCommand {
    type Side = Write;
    const TAG: &'static str = "RevokeOrganizationRoleCommand";
    type Success = ();
    type Failure = RevokeOrganizationRoleError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum RevokeOrganizationRoleError {
    #[error(transparent)]
    DoesNotHaveOrganizationRole(DoesNotHaveOrganizationRole),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<DoesNotHaveOrganizationRole> for RevokeOrganizationRoleError {
    fn from(error: DoesNotHaveOrganizationRole) -> Self {
        Self::DoesNotHaveOrganizationRole(error)
    }
}

impl From<PersistenceUnavailable> for RevokeOrganizationRoleError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
    use organization_domain::organization_roles::errors::DoesNotHaveOrganizationRole;
    use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject;
    use uuid::Uuid;

    use super::{RevokeOrganizationRoleCommand, RevokeOrganizationRoleError};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));
    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for RevokeOrganizationRoleCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: USER,
                organization_id: ORGANIZATION,
                role: OrganizationRoleValueObject::Admin,
            }]
        }
    }

    impl Sample for RevokeOrganizationRoleError {
        fn samples() -> Vec<Self> {
            vec![
                DoesNotHaveOrganizationRole {
                    user_id: USER,
                    organization_id: ORGANIZATION,
                    role: OrganizationRoleValueObject::Admin,
                }
                .into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
