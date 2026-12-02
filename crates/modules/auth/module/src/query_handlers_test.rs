use auth_application::queries::AuthQueryGroup;
use auth_application::queries::find_api_token_by_hash::query::FindApiTokenByHashQuery;
use auth_application::queries::find_current_user::query::FindCurrentUserQuery;
use auth_application::queries::find_session::query::FindSessionQuery;
use auth_application::queries::list_my_api_tokens::query::ListMyApiTokensQuery;
use cqrs::testing::check_serializable;
use pretty_assertions::assert_eq;

#[test]
fn every_auth_query_can_travel_as_json() {
    let problems = check_serializable::<AuthQueryGroup>()
        .message::<FindCurrentUserQuery>()
        .message::<FindSessionQuery>()
        .message::<FindApiTokenByHashQuery>()
        .message::<ListMyApiTokensQuery>()
        .finish();

    assert_eq!(problems, vec![]);
}
