//! `OrganizationContract.AdminGroup`: the `organizationAdmin` group, under `/admin/orgs`.

use serde::{Deserialize, Serialize};

use crate::decode::{Validate, check, serde_js};
use crate::organization::Organization;

/// `includeDeleted` is the literal string `"true"` or `"false"`, never a boolean.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IncludeDeleted {
    True,
    False,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindAllOrganizationsParams {
    #[serde(
        deserialize_with = "serde_js::int_from_string",
        serialize_with = "serde_js::int_to_string"
    )]
    pub page: i64,
    #[serde(
        deserialize_with = "serde_js::int_from_string",
        serialize_with = "serde_js::int_to_string"
    )]
    pub page_size: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_deleted: Option<IncludeDeleted>,
}

impl FindAllOrganizationsParams {
    /// How the TS endpoint reads the flag: only `"true"` includes the deleted.
    pub fn includes_deleted(&self) -> bool {
        self.include_deleted == Some(IncludeDeleted::True)
    }
}

impl Validate for FindAllOrganizationsParams {
    fn validate(self) -> Result<Self, String> {
        check::between("page", self.page, 1, i64::MAX)?;
        check::between("pageSize", self.page_size, 1, 100)?;
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginatedOrganizations {
    pub organizations: Vec<Organization>,
    pub page: i64,
    pub page_size: i64,
    pub total: i64,
}

pub type FindAllSuccess = PaginatedOrganizations;
