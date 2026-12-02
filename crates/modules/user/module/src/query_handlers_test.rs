use cqrs::testing::check_serializable;
use pretty_assertions::assert_eq;
use user_application::queries::UserQueryGroup;
use user_application::queries::find_user_id_by_email::query::FindUserIdByEmailQuery;
use user_application::queries::find_users::query::FindUsersQuery;
use user_application::queries::find_users_by_ids::query::FindUsersByIdsQuery;

#[test]
fn every_user_query_can_travel_as_json() {
    let problems = check_serializable::<UserQueryGroup>()
        .message::<FindUsersQuery>()
        .message::<FindUsersByIdsQuery>()
        .message::<FindUserIdByEmailQuery>()
        .finish();

    assert_eq!(problems, vec![]);
}
