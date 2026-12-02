use cqrs::{Message, Read};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

/// Whether a user belongs to an organization. A policy query: this module's policies and peers'
/// authorization checks ask it, so its shape is a published contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindMembershipQuery {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MembershipView {
    pub is_member: bool,
}

impl Message for FindMembershipQuery {
    type Side = Read;
    const TAG: &'static str = "FindMembershipQuery";
    type Success = MembershipView;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, UserId};
    use uuid::Uuid;

    use super::{FindMembershipQuery, MembershipView};

    impl Sample for FindMembershipQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: UserId::new(Uuid::from_u128(1)),
                organization_id: OrganizationId::new(Uuid::from_u128(2)),
            }]
        }
    }

    impl Sample for MembershipView {
        fn samples() -> Vec<Self> {
            vec![Self { is_member: true }, Self { is_member: false }]
        }
    }
}
