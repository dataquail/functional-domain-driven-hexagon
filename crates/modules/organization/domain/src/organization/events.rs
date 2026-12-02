use kernel::ddd::{Event, OrganizationId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "OrganizationCreated", rename_all = "camelCase")]
pub struct OrganizationCreated {
    pub organization_id: OrganizationId,
    pub name: String,
}

impl Event for OrganizationCreated {
    const TAG: &'static str = "OrganizationCreated";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "_tag",
    rename = "OrganizationSoftDeleted",
    rename_all = "camelCase"
)]
pub struct OrganizationSoftDeleted {
    pub organization_id: OrganizationId,
}

impl Event for OrganizationSoftDeleted {
    const TAG: &'static str = "OrganizationSoftDeleted";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "_tag",
    rename = "OrganizationRestored",
    rename_all = "camelCase"
)]
pub struct OrganizationRestored {
    pub organization_id: OrganizationId,
}

impl Event for OrganizationRestored {
    const TAG: &'static str = "OrganizationRestored";
}
