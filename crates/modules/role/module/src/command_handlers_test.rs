use cqrs::testing::check_serializable;
use pretty_assertions::assert_eq;
use role_application::commands::RoleCommandGroup;
use role_application::commands::grant_role::command::GrantRoleCommand;
use role_application::commands::revoke_role::command::RevokeRoleCommand;

#[test]
fn every_role_command_can_travel_as_json() {
    let problems = check_serializable::<RoleCommandGroup>()
        .message::<GrantRoleCommand>()
        .message::<RevokeRoleCommand>()
        .finish();

    assert_eq!(problems, vec![]);
}
