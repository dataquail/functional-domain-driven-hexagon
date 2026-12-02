//! `OrganizationContract.InvitationGroup`: the `invitations` group, under `/invitations`.

use serde::{Deserialize, Serialize};

use crate::decode::path_params;
use crate::ids::OrganizationId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptInvitationResponse {
    pub organization_id: OrganizationId,
}

path_params!(TokenParams {
    token: String = "token"
});

pub type AcceptSuccess = AcceptInvitationResponse;
