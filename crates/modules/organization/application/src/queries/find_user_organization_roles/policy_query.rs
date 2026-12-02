use cqrs::{Message, Read};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

/// The organization roles a user holds in one organization, as bare role names. A policy query:
/// this module's policies and peers' authorization checks ask it, so its shape is a published
/// contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindUserOrganizationRolesQuery {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserOrganizationRolesView {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
    pub roles: Vec<String>,
}

impl Message for FindUserOrganizationRolesQuery {
    type Side = Read;
    const TAG: &'static str = "FindUserOrganizationRolesQuery";
    type Success = UserOrganizationRolesView;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, UserId};
    use uuid::Uuid;

    use super::{FindUserOrganizationRolesQuery, UserOrganizationRolesView};

    const USER: UserId = UserId::new(Uuid::from_u128(1));
    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));

    impl Sample for FindUserOrganizationRolesQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: USER,
                organization_id: ORGANIZATION,
            }]
        }
    }

    impl Sample for UserOrganizationRolesView {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: USER,
                organization_id: ORGANIZATION,
                roles: vec!["admin".to_owned()],
            }]
        }
    }
}
