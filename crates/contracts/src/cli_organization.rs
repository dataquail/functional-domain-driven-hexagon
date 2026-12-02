//! `CliOrganizationContract.ts`: the `cliOrganization` group, under `/cli/orgs`.

use serde::{Deserialize, Serialize};

use crate::ids::OrganizationId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CliOrganization {
    pub id: OrganizationId,
    pub name: String,
    pub is_admin: bool,
}

pub type ListMineSuccess = Vec<CliOrganization>;
