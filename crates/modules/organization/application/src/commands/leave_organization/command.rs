use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use organization_domain::membership::errors::{MembershipMissingError, MembershipNotFound};
use serde::{Deserialize, Serialize};

/// The caller leaves an organization they belong to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaveOrganizationCommand {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
}

impl Message for LeaveOrganizationCommand {
    type Side = Write;
    const TAG: &'static str = "LeaveOrganizationCommand";
    type Success = ();
    type Failure = LeaveOrganizationError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum LeaveOrganizationError {
    #[error(transparent)]
    MembershipNotFound(MembershipNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<MembershipNotFound> for LeaveOrganizationError {
    fn from(error: MembershipNotFound) -> Self {
        Self::MembershipNotFound(error)
    }
}

impl From<PersistenceUnavailable> for LeaveOrganizationError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

impl From<MembershipMissingError> for LeaveOrganizationError {
    fn from(error: MembershipMissingError) -> Self {
        match error {
            MembershipMissingError::MembershipNotFound(inner) => Self::MembershipNotFound(inner),
            MembershipMissingError::PersistenceUnavailable(inner) => {
                Self::PersistenceUnavailable(inner)
            }
        }
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
    use organization_domain::membership::errors::MembershipNotFound;
    use uuid::Uuid;

    use super::{LeaveOrganizationCommand, LeaveOrganizationError};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));
    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for LeaveOrganizationCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: USER,
                organization_id: ORGANIZATION,
            }]
        }
    }

    impl Sample for LeaveOrganizationError {
        fn samples() -> Vec<Self> {
            vec![
                MembershipNotFound {
                    user_id: USER,
                    organization_id: ORGANIZATION,
                }
                .into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
