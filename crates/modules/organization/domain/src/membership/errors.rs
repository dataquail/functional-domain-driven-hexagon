use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("MembershipNotFound: {user_id} in {organization_id}")]
pub struct MembershipNotFound {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
}

impl MembershipNotFound {
    pub const TAG: &'static str = "MembershipNotFound";
}

/// What `delete_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MembershipMissingError {
    #[error(transparent)]
    MembershipNotFound(MembershipNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<MembershipNotFound> for MembershipMissingError {
    fn from(error: MembershipNotFound) -> Self {
        Self::MembershipNotFound(error)
    }
}

impl From<PersistenceUnavailable> for MembershipMissingError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}
