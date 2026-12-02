use std::collections::BTreeSet;
use std::sync::Arc;

use database::{Config, Database};
use platform_infra::cqrs_runtime::{CqrsRuntime, CqrsRuntimeOptions};
use platform_infra::email::LogMailer;
use pretty_assertions::assert_eq;
use test_support::fakes::{CryptoFake, FakeAuthenticator, FixedClock, UnreachableIssuer};

use crate::modules::{APPLICATION_MODULES, Modules};
use crate::{
    Application, ApplicationAdapters, ApplicationEnvironment, AssemblyError, Authentication,
    build_application,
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
            "CreateWalletCommand",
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

#[tokio::test]
async fn a_module_built_twice_on_one_runtime_fails_assembly_with_its_duplicate_subscription() {
    let database = Database::connect(&Config::new("postgres://localhost:1/unused_test")).unwrap();
    let runtime = CqrsRuntime::new(database, CqrsRuntimeOptions::default());
    let config = platform_infra::config::Config::for_tests();
    let assemble_all = || {
        let modules = Modules::new(
            &runtime,
            Arc::new(FixedClock::new()),
            Arc::new(CryptoFake::new()),
            &config,
            Arc::new(UnreachableIssuer),
            Arc::new(LogMailer),
        );
        APPLICATION_MODULES
            .iter()
            .filter_map(|module| (module.assemble)(&modules).err())
            .map(|error| match error {
                AssemblyError::Subscription(duplicate) => duplicate.name,
                other => format!("unexpected: {other}"),
            })
            .collect::<Vec<_>>()
    };

    assert_eq!(assemble_all(), Vec::<String>::new());
    assert_eq!(
        assemble_all(),
        vec!["organization.sendInvitationEmail".to_owned()]
    );
}
