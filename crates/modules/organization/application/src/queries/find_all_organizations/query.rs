use cqrs::{Message, Read};
use database::rows::OrganizationRow;
use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// The super-admin listing of every organization, paged. Soft-deleted rows only on request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindAllOrganizationsQuery {
    pub page: i64,
    pub page_size: i64,
    pub include_deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationView {
    pub id: OrganizationId,
    pub name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub deleted_at: Option<OffsetDateTime>,
}

impl From<OrganizationRow> for OrganizationView {
    fn from(row: OrganizationRow) -> Self {
        Self {
            id: OrganizationId::new(row.id),
            name: row.name,
            created_at: row.created_at,
            updated_at: row.updated_at,
            deleted_at: row.deleted_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationsPage {
    pub organizations: Vec<OrganizationView>,
    pub page: i64,
    pub page_size: i64,
    pub total: i64,
}

impl Message for FindAllOrganizationsQuery {
    type Side = Read;
    const TAG: &'static str = "FindAllOrganizationsQuery";
    type Success = OrganizationsPage;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::OrganizationId;
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::{FindAllOrganizationsQuery, OrganizationView, OrganizationsPage};

    impl Sample for FindAllOrganizationsQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                page: 1,
                page_size: 20,
                include_deleted: true,
            }]
        }
    }

    impl Sample for OrganizationView {
        fn samples() -> Vec<Self> {
            let organization = |deleted_at| Self {
                id: OrganizationId::new(Uuid::from_u128(1)),
                name: "Acme".to_owned(),
                created_at: OffsetDateTime::UNIX_EPOCH,
                updated_at: OffsetDateTime::UNIX_EPOCH,
                deleted_at,
            };
            vec![
                organization(None),
                organization(Some(OffsetDateTime::UNIX_EPOCH)),
            ]
        }
    }

    impl Sample for OrganizationsPage {
        fn samples() -> Vec<Self> {
            vec![Self {
                organizations: OrganizationView::samples(),
                page: 1,
                page_size: 20,
                total: 2,
            }]
        }
    }
}
