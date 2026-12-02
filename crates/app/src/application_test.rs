use std::collections::BTreeSet;
use std::sync::Arc;

use database::{Config, Database};
use pretty_assertions::assert_eq;
use test_support::fakes::{FakeAuthenticator, UnreachableIssuer};

use crate::{
    Application, ApplicationAdapters, ApplicationEnvironment, Authentication, build_application,
};

fn application() -> Application {
    let database = Database::connect(&Config::new("postgres://localhost:1/unused_test")).unwrap();
    let environment = ApplicationEnvironment::new(
        database,
        platform_infra::config::Config::for_tests(),
        Authentication::Fixed(Arc::new(FakeAuthenticator::super_admin())),
        ApplicationAdapters {
            issuer_transport: Arc::new(UnreachableIssuer),
        },
    );
    build_application(environment).unwrap()
}

#[tokio::test]
async fn the_command_bus_routes_every_modules_commands() {
    assert_eq!(
        application().command_bus.tags(),
        BTreeSet::from([
            "AcceptInvitationCommand",
            "ApproveDeviceGrantCommand",
            "CreateOrganizationCommand",
            "CreateUserCommand",
            "DeleteUserCommand",
            "GrantOrganizationRoleCommand",
            "GrantRoleCommand",
            "InviteUserCommand",
            "LeaveOrganizationCommand",
            "MintApiTokenCommand",
            "PollDeviceGrantCommand",
            "RemoveMemberCommand",
            "ResendInvitationCommand",
            "RestoreOrganizationCommand",
            "RevokeApiTokenCommand",
            "RevokeInvitationCommand",
            "RevokeOrganizationRoleCommand",
            "RevokeRoleCommand",
            "RevokeSessionCommand",
            "SendInvitationEmailCommand",
            "SignInCommand",
            "SoftDeleteOrganizationCommand",
            "StartDeviceGrantCommand",
            "TouchApiTokenCommand",
            "TouchSessionCommand",
        ])
    );
}

#[tokio::test]
async fn the_query_bus_routes_no_role_policy_query() {
    assert_eq!(
        application().query_bus.tags(),
        BTreeSet::from([
            "FindAllOrganizationsQuery",
            "FindApiTokenByHashQuery",
            "FindCurrentUserQuery",
            "FindMembershipQuery",
            "FindMyOrganizationsQuery",
            "FindOrganizationByIdQuery",
            "FindOrganizationMembershipsQuery",
            "FindPendingInvitationsQuery",
            "FindSessionQuery",
            "FindUserIdByEmailQuery",
            "FindUserOrganizationRolesQuery",
            "FindUsersByIdsQuery",
            "FindUsersQuery",
            "ListMyApiTokensQuery",
        ])
    );
}
