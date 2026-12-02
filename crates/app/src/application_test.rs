use std::collections::BTreeSet;
use std::sync::Arc;

use database::{Config, Database};
use platform_infra::config::Config as PlatformConfig;
use pretty_assertions::assert_eq;
use test_support::fakes::FakeAuthenticator;

use crate::{Application, ApplicationEnvironment, build_application};

fn application() -> Application {
    let database = Database::connect(&Config::new("postgres://localhost:1/unused_test")).unwrap();
    let environment = ApplicationEnvironment::new(
        database,
        Arc::new(FakeAuthenticator::super_admin()),
        PlatformConfig::for_tests(),
    );
    build_application(environment).unwrap()
}

#[tokio::test]
async fn the_command_bus_routes_every_modules_commands() {
    assert_eq!(
        application().command_bus.tags(),
        BTreeSet::from([
            "AcceptInvitationCommand",
            "CreateOrganizationCommand",
            "CreateUserCommand",
            "DeleteUserCommand",
            "GrantOrganizationRoleCommand",
            "GrantRoleCommand",
            "InviteUserCommand",
            "LeaveOrganizationCommand",
            "RemoveMemberCommand",
            "ResendInvitationCommand",
            "RestoreOrganizationCommand",
            "RevokeInvitationCommand",
            "RevokeOrganizationRoleCommand",
            "RevokeRoleCommand",
            "SendInvitationEmailCommand",
            "SoftDeleteOrganizationCommand",
        ])
    );
}

#[tokio::test]
async fn the_query_bus_routes_no_role_policy_query() {
    assert_eq!(
        application().query_bus.tags(),
        BTreeSet::from([
            "FindAllOrganizationsQuery",
            "FindMembershipQuery",
            "FindMyOrganizationsQuery",
            "FindOrganizationByIdQuery",
            "FindOrganizationMembershipsQuery",
            "FindPendingInvitationsQuery",
            "FindUserIdByEmailQuery",
            "FindUserOrganizationRolesQuery",
            "FindUsersByIdsQuery",
            "FindUsersQuery"
        ])
    );
}
