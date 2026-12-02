use cqrs::testing::check_serializable;
use pretty_assertions::assert_eq;
use role_application::queries::RoleQueryGroup;
use role_application::queries::find_user_roles::policy_query::FindUserRolesQuery;

#[test]
fn every_role_query_can_travel_as_json() {
    let problems = check_serializable::<RoleQueryGroup>()
        .message::<FindUserRolesQuery>()
        .finish();

    assert_eq!(problems, vec![]);
}
