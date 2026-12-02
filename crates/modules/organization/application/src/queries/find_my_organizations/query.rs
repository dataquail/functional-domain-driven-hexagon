use cqrs::{Message, Read};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// The active organizations a user belongs to, each flagged with whether they administer it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindMyOrganizationsQuery {
    pub user_id: UserId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MyOrganizationView {
    pub id: OrganizationId,
    pub name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub deleted_at: Option<OffsetDateTime>,
    pub is_admin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MyOrganizationsView {
    pub organizations: Vec<MyOrganizationView>,
}

impl Message for FindMyOrganizationsQuery {
    type Side = Read;
    const TAG: &'static str = "FindMyOrganizationsQuery";
    type Success = MyOrganizationsView;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, UserId};
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::{FindMyOrganizationsQuery, MyOrganizationView, MyOrganizationsView};

    impl Sample for FindMyOrganizationsQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                user_id: UserId::new(Uuid::from_u128(1)),
            }]
        }
    }

    impl Sample for MyOrganizationsView {
        fn samples() -> Vec<Self> {
            vec![Self {
                organizations: vec![MyOrganizationView {
                    id: OrganizationId::new(Uuid::from_u128(2)),
                    name: "Acme".to_owned(),
                    created_at: OffsetDateTime::UNIX_EPOCH,
                    updated_at: OffsetDateTime::UNIX_EPOCH,
                    deleted_at: None,
                    is_admin: true,
                }],
            }]
        }
    }
}
