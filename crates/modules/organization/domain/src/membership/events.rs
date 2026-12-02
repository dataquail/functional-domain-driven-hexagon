use kernel::ddd::{Event, OrganizationId, UserId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "MembershipCreated", rename_all = "camelCase")]
pub struct MembershipCreated {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
}

impl Event for MembershipCreated {
    const TAG: &'static str = "MembershipCreated";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "MembershipRevoked", rename_all = "camelCase")]
pub struct MembershipRevoked {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
}

impl Event for MembershipRevoked {
    const TAG: &'static str = "MembershipRevoked";
}
