//! `OrganizationContract.ts`: the `organization` group, under `/orgs`.

use serde::{Deserialize, Serialize};

use crate::datetime::DateTimeUtc;
use crate::decode::{Validate, check, path_params, serde_js};
use crate::error::contract_error;
use crate::ids::{InvitationId, OrganizationId, UserId};

contract_error!(OrganizationNotFoundError = 404 { organization_id: OrganizationId, message: String });
contract_error!(OrganizationNotDeletedError = 409 { organization_id: OrganizationId, message: String });
contract_error!(InvitationNotFoundError = 404 { message: String });
contract_error!(InvitationGoneError = 410 { reason: InvitationGoneReason, message: String });
contract_error!(MembershipNotFoundError = 404 { message: String });
contract_error!(OrganizationRoleConflictError = 409 { reason: OrganizationRoleConflictReason, message: String });
contract_error!(SuperAdminCannotOwnOrganizationError = 409 { message: String });

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvitationGoneReason {
    Accepted,
    Revoked,
    Expired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationRoleConflictReason {
    AlreadyAdmin,
    NotAdmin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Organization {
    pub id: OrganizationId,
    pub name: String,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
    #[serde(deserialize_with = "serde_js::nullable")]
    pub deleted_at: Option<DateTimeUtc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MyOrganization {
    pub id: OrganizationId,
    pub name: String,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
    #[serde(deserialize_with = "serde_js::nullable")]
    pub deleted_at: Option<DateTimeUtc>,
    pub is_admin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateOrganizationPayload {
    pub name: String,
}

impl Validate for CreateOrganizationPayload {
    fn validate(self) -> Result<Self, String> {
        check::length_between("name", &self.name, 1, 255)?;
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateOrganizationResponse {
    pub id: OrganizationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteUserPayload {
    pub email: String,
}

impl Validate for InviteUserPayload {
    fn validate(self) -> Result<Self, String> {
        check::length_between("email", &self.email, 3, 320)?;
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteUserResponse {
    pub invitation_id: InvitationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationMember {
    pub user_id: UserId,
    pub email: String,
    pub joined_at: DateTimeUtc,
    pub is_admin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrganizationMembersResponse {
    pub members: Vec<OrganizationMember>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PendingInvitationStatus {
    Pending,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingInvitation {
    pub invitation_id: InvitationId,
    pub invitee_email: String,
    pub status: PendingInvitationStatus,
    pub expires_at: DateTimeUtc,
    pub created_at: DateTimeUtc,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingInvitationsResponse {
    pub invitations: Vec<PendingInvitation>,
}

path_params!(OrganizationIdParams {
    id: OrganizationId = "id"
});
path_params!(OrgParams {
    org_id: OrganizationId = "orgId"
});
path_params!(OrgInvitationParams {
    org_id: OrganizationId = "orgId",
    invitation_id: InvitationId = "invitationId"
});
path_params!(OrgMemberParams {
    org_id: OrganizationId = "orgId",
    user_id: UserId = "userId"
});

pub type FindMineSuccess = Vec<MyOrganization>;
pub type CreateSuccess = CreateOrganizationResponse;
pub type InviteUserSuccess = InviteUserResponse;
pub type FindInvitationsSuccess = PendingInvitationsResponse;
pub type FindMembersSuccess = OrganizationMembersResponse;
