use kernel::ddd::{Event, InvitationId, OrganizationId, UserId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "InvitationIssued", rename_all = "camelCase")]
pub struct InvitationIssued {
    pub invitation_id: InvitationId,
    pub organization_id: OrganizationId,
    pub invitee_email: String,
}

impl Event for InvitationIssued {
    const TAG: &'static str = "InvitationIssued";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "InvitationAccepted", rename_all = "camelCase")]
pub struct InvitationAccepted {
    pub invitation_id: InvitationId,
    pub organization_id: OrganizationId,
    pub user_id: UserId,
}

impl Event for InvitationAccepted {
    const TAG: &'static str = "InvitationAccepted";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "InvitationRevoked", rename_all = "camelCase")]
pub struct InvitationRevoked {
    pub invitation_id: InvitationId,
    pub organization_id: OrganizationId,
}

impl Event for InvitationRevoked {
    const TAG: &'static str = "InvitationRevoked";
}

/// A fresh token and expiry replaced the old ones, so the previous accept link stops working.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "InvitationReissued", rename_all = "camelCase")]
pub struct InvitationReissued {
    pub invitation_id: InvitationId,
    pub organization_id: OrganizationId,
    pub invitee_email: String,
}

impl Event for InvitationReissued {
    const TAG: &'static str = "InvitationReissued";
}
