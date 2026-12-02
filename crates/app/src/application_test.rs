use std::collections::BTreeSet;
use std::sync::Arc;

use billing_module::platform::BillingGatewayFake;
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

fn test_adapters() -> ApplicationAdapters {
    ApplicationAdapters {
        issuer_transport: Arc::new(UnreachableIssuer),
        billing_gateway: Arc::new(BillingGatewayFake::new()),
    }
}

fn application() -> Application {
    let database = Database::connect(&Config::new("postgres://localhost:1/unused_test")).unwrap();
    let environment = ApplicationEnvironment::new(
        database,
        platform_infra::config::Config::for_tests(),
        Authentication::Fixed(Arc::new(FakeAuthenticator::super_admin())),
        test_adapters(),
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
            "CancelSubscriptionCommand",
            "CompleteTodoCommand",
            "CreateOrganizationCommand",
            "CreateTodoCommand",
            "CreateUserCommand",
            "CreateWalletCommand",
            "DeleteTodoCommand",
            "DeleteUserCommand",
            "GrantOrganizationRoleCommand",
            "GrantRoleCommand",
            "IngestStripeWebhookCommand",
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
            "StartSubscriptionCommand",
            "SyncSubscriptionCommand",
            "TouchApiTokenCommand",
            "TouchSessionCommand",
            "UpdateTodoCommand",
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
            "FindSubscriptionByOrganizationQuery",
            "FindTodoOrganizationQuery",
            "FindUserIdByEmailQuery",
            "FindUserOrganizationRolesQuery",
            "FindUsersByIdsQuery",
            "FindUsersQuery",
            "ListMyApiTokensQuery",
            "ListTodosQuery",
        ])
    );
}

/// Every module reaching organization fails with organization's refusal, so the names are a set.
#[tokio::test]
async fn a_module_built_twice_on_one_runtime_fails_assembly_with_its_duplicate_subscription() {
    let database = Database::connect(&Config::new("postgres://localhost:1/unused_test")).unwrap();
    let runtime = CqrsRuntime::new(database, CqrsRuntimeOptions::default());
    let config = platform_infra::config::Config::for_tests();
    let adapters = test_adapters();
    let assemble_all = || {
        let modules = Modules::new(
            &runtime,
            Arc::new(FixedClock::new()),
            Arc::new(CryptoFake::new()),
            &config,
            &adapters,
            Arc::new(LogMailer),
        );
        APPLICATION_MODULES
            .iter()
            .filter_map(|module| (module.assemble)(&modules).err())
            .map(|error| match error {
                AssemblyError::Subscription(duplicate) => duplicate.name,
                other => format!("unexpected: {other}"),
            })
            .collect::<BTreeSet<_>>()
    };

    assert_eq!(assemble_all(), BTreeSet::new());
    assert_eq!(
        assemble_all(),
        BTreeSet::from(["organization.sendInvitationEmail".to_owned()])
    );
}

#[test]
fn assembles_over_the_live_adapters() {
    let database = Database::connect(&Config::new("postgres://localhost:1/unused_test")).unwrap();
    let config = platform_infra::config::Config::for_tests();
    let adapters = ApplicationAdapters::live(
        &config,
        Arc::new(UnreachableIssuer),
        Arc::new(UnreachableIssuer),
    );
    let environment = ApplicationEnvironment::new(database, config, Authentication::Live, adapters);
    assert!(build_application(environment).is_ok());
}
