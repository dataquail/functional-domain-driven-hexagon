use cqrs::{Message, Read};
use database::rows::UserRow;
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindUsersQuery {
    pub page: i64,
    pub page_size: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddressView {
    pub country: String,
    pub street: String,
    pub postal_code: String,
}

/// `address` is `null` for a user provisioned without one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserView {
    pub id: UserId,
    pub email: String,
    pub address: Option<AddressView>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl From<UserRow> for UserView {
    fn from(row: UserRow) -> Self {
        let address = match (row.country, row.street, row.postal_code) {
            (Some(country), Some(street), Some(postal_code)) => Some(AddressView {
                country,
                street,
                postal_code,
            }),
            _ => None,
        };
        Self {
            id: UserId::new(row.id),
            email: row.email,
            address,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsersPage {
    pub users: Vec<UserView>,
    pub page: i64,
    pub page_size: i64,
    pub total: i64,
}

impl Message for FindUsersQuery {
    type Side = Read;
    const TAG: &'static str = "FindUsersQuery";
    type Success = UsersPage;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::UserId;
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::{AddressView, FindUsersQuery, UserView, UsersPage};

    impl Sample for FindUsersQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                page: 1,
                page_size: 10,
            }]
        }
    }

    impl Sample for UserView {
        fn samples() -> Vec<Self> {
            let user = |address| Self {
                id: UserId::new(Uuid::from_u128(1)),
                email: "alice@example.com".to_owned(),
                address,
                created_at: OffsetDateTime::UNIX_EPOCH,
                updated_at: OffsetDateTime::UNIX_EPOCH,
            };
            vec![
                user(None),
                user(Some(AddressView {
                    country: "USA".to_owned(),
                    street: "123 Main St".to_owned(),
                    postal_code: "12345".to_owned(),
                })),
            ]
        }
    }

    impl Sample for UsersPage {
        fn samples() -> Vec<Self> {
            vec![Self {
                users: UserView::samples(),
                page: 1,
                page_size: 10,
                total: 2,
            }]
        }
    }
}
