use cqrs::{Dispatcher, DispatcherOptions, handler, handlers_of};
use kernel::ddd::UserId;
use organization_domain::ports::acl::users_lookup_acl::{UserLookupView, UsersLookup};
use organization_imports::user_access_queries::{AddressView, FindUsersByIdsQuery, UserView};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;

use super::acl_live::UsersLookupLive;

const USER_A: UserId = UserId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const USER_B: UserId = UserId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));

cqrs::query_group! {
    struct StubUserQueries;
    struct StubUserHandlers {
        find_users_by_ids: FindUsersByIdsQuery,
    }
}

fn users_lookup() -> UsersLookupLive<StubUserQueries> {
    UsersLookupLive::new(Dispatcher::new(
        handlers_of(StubUserHandlers {
            find_users_by_ids: handler(|query: FindUsersByIdsQuery| async move {
                Ok(query
                    .ids
                    .into_iter()
                    .map(|id| UserView {
                        id,
                        email: format!("{id}@example.com"),
                        address: Some(AddressView {
                            country: "N/A".to_owned(),
                            street: "N/A".to_owned(),
                            postal_code: "N/A".to_owned(),
                        }),
                        created_at: datetime!(2026-01-01 00:00 UTC),
                        updated_at: datetime!(2026-01-01 00:00 UTC),
                    })
                    .collect())
            }),
        }),
        DispatcherOptions::new(),
    ))
}

#[tokio::test]
async fn maps_each_user_id_to_a_user_id_email_view_in_input_order() {
    assert_eq!(
        users_lookup().find_by_ids(&[USER_A, USER_B]).await.unwrap(),
        vec![
            UserLookupView {
                user_id: USER_A,
                email: format!("{USER_A}@example.com"),
            },
            UserLookupView {
                user_id: USER_B,
                email: format!("{USER_B}@example.com"),
            },
        ]
    );
}
