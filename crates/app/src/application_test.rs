use std::collections::BTreeSet;
use std::sync::Arc;

use database::{Config, Database};
use pretty_assertions::assert_eq;
use test_support::fakes::FakeAuthenticator;

use crate::{Application, ApplicationEnvironment, build_application};

fn application() -> Application {
    let database = Database::connect(&Config::new("postgres://localhost:1/unused_test")).unwrap();
    let environment =
        ApplicationEnvironment::new(database, Arc::new(FakeAuthenticator::super_admin()));
    build_application(environment).unwrap()
}

#[tokio::test]
async fn the_command_bus_routes_every_modules_commands() {
    assert_eq!(
        application().command_bus.tags(),
        BTreeSet::from([
            "CreateUserCommand",
            "DeleteUserCommand",
            "GrantRoleCommand",
            "RevokeRoleCommand",
        ])
    );
}

#[tokio::test]
async fn the_query_bus_routes_no_policy_query() {
    assert_eq!(
        application().query_bus.tags(),
        BTreeSet::from([
            "FindUserIdByEmailQuery",
            "FindUsersByIdsQuery",
            "FindUsersQuery"
        ])
    );
}
