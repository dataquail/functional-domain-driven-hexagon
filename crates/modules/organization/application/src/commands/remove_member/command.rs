use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use organization_domain::membership::errors::{MembershipMissingError, MembershipNotFound};
use serde::{Deserialize, Serialize};

/// An organization admin removes a member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveMemberCommand {
    pub target_user_id: UserId,
    pub organization_id: OrganizationId,
    pub actor_user_id: UserId,
}

impl Message for RemoveMemberCommand {
    type Side = Write;
    const TAG: &'static str = "RemoveMemberCommand";
    type Success = ();
    type Failure = RemoveMemberError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum RemoveMemberError {
    #[error(transparent)]
    MembershipNotFound(MembershipNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<MembershipNotFound> for RemoveMemberError {
    fn from(error: MembershipNotFound) -> Self {
        Self::MembershipNotFound(error)
    }
}

impl From<PersistenceUnavailable> for RemoveMemberError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

impl From<MembershipMissingError> for RemoveMemberError {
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

    use super::{RemoveMemberCommand, RemoveMemberError};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));
    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for RemoveMemberCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                target_user_id: USER,
                organization_id: ORGANIZATION,
                actor_user_id: USER,
            }]
        }
    }

    impl Sample for RemoveMemberError {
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
