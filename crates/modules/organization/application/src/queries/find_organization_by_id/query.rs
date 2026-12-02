use cqrs::{Message, Read};
use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use serde::{Deserialize, Serialize};

/// Resolves the `organization` resource for the policies. Soft-deleted organizations resolve
/// too, so restoring one can be authorized.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindOrganizationByIdQuery {
    pub organization_id: OrganizationId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationByIdView {
    pub organization_id: OrganizationId,
}

impl Message for FindOrganizationByIdQuery {
    type Side = Read;
    const TAG: &'static str = "FindOrganizationByIdQuery";
    type Success = Option<OrganizationByIdView>;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::OrganizationId;
    use uuid::Uuid;

    use super::{FindOrganizationByIdQuery, OrganizationByIdView};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(1));

    impl Sample for FindOrganizationByIdQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: ORGANIZATION,
            }]
        }
    }

    impl Sample for OrganizationByIdView {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: ORGANIZATION,
            }]
        }
    }
}
