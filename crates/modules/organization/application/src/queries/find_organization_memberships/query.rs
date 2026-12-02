use cqrs::{Message, Read};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// An organization's members, oldest first, with each one's email and whether they are an admin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindOrganizationMembershipsQuery {
    pub organization_id: OrganizationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationMemberView {
    pub user_id: UserId,
    pub email: String,
    #[serde(with = "time::serde::rfc3339")]
    pub joined_at: OffsetDateTime,
    pub is_admin: bool,
}

impl Message for FindOrganizationMembershipsQuery {
    type Side = Read;
    const TAG: &'static str = "FindOrganizationMembershipsQuery";
    type Success = Vec<OrganizationMemberView>;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, UserId};
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::{FindOrganizationMembershipsQuery, OrganizationMemberView};

    impl Sample for FindOrganizationMembershipsQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: OrganizationId::new(Uuid::from_u128(1)),
            }]
        }
    }

    impl Sample for OrganizationMemberView {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: UserId::new(Uuid::from_u128(2)),
                email: "alice@example.com".to_owned(),
                joined_at: OffsetDateTime::UNIX_EPOCH,
                is_admin: false,
            }]
        }
    }
}
