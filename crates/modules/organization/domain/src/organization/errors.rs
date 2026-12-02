use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("OrganizationNotFound: {organization_id}")]
pub struct OrganizationNotFound {
    pub organization_id: OrganizationId,
}

impl OrganizationNotFound {
    pub const TAG: &'static str = "OrganizationNotFound";
}

/// An organization is soft-deleted at most once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("OrganizationAlreadyDeleted: {organization_id}")]
pub struct OrganizationAlreadyDeleted {
    pub organization_id: OrganizationId,
}

impl OrganizationAlreadyDeleted {
    pub const TAG: &'static str = "OrganizationAlreadyDeleted";
}

/// Only a soft-deleted organization can be restored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("OrganizationNotDeleted: {organization_id}")]
pub struct OrganizationNotDeleted {
    pub organization_id: OrganizationId,
}

impl OrganizationNotDeleted {
    pub const TAG: &'static str = "OrganizationNotDeleted";
}

/// A model invariant, not an aggregate one: a super-admin neither owns nor joins an organization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("SuperAdminCannotOwnOrganization: {user_id}")]
pub struct SuperAdminCannotOwnOrganization {
    pub user_id: UserId,
}

impl SuperAdminCannotOwnOrganization {
    pub const TAG: &'static str = "SuperAdminCannotOwnOrganization";
}

/// What `update_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OrganizationMissingError {
    #[error(transparent)]
    OrganizationNotFound(OrganizationNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<OrganizationNotFound> for OrganizationMissingError {
    fn from(error: OrganizationNotFound) -> Self {
        Self::OrganizationNotFound(error)
    }
}

impl From<PersistenceUnavailable> for OrganizationMissingError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}
