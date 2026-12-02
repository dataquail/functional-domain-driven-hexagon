use kernel::ddd::{OrganizationId, UserId};
use serde::{Deserialize, Serialize};

use super::organization_role_value_object::OrganizationRoleValueObject;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("AlreadyHasOrganizationRole: {user_id} holds {role} in {organization_id}")]
pub struct AlreadyHasOrganizationRole {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
    pub role: OrganizationRoleValueObject,
}

impl AlreadyHasOrganizationRole {
    pub const TAG: &'static str = "AlreadyHasOrganizationRole";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("DoesNotHaveOrganizationRole: {user_id} lacks {role} in {organization_id}")]
pub struct DoesNotHaveOrganizationRole {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
    pub role: OrganizationRoleValueObject,
}

impl DoesNotHaveOrganizationRole {
    pub const TAG: &'static str = "DoesNotHaveOrganizationRole";
}

/// The actor of a grant is never its target, whatever the policy decided.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("CannotPromoteSelfInOrganization: {user_id} in {organization_id}")]
pub struct CannotPromoteSelfInOrganization {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
}

impl CannotPromoteSelfInOrganization {
    pub const TAG: &'static str = "CannotPromoteSelfInOrganization";
}
