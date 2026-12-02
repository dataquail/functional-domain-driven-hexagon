use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use billing_module::platform::BillingGatewayFake;
use database::{Config, Database};
use platform_infra::config::Config as AppConfig;
use platform_infra::cqrs_runtime::{CqrsRuntime, CqrsRuntimeOptions};
use platform_infra::email::LogMailer;
use pretty_assertions::assert_eq;
use test_support::fakes::{CryptoFake, FixedClock, UnreachableIssuer};

use crate::ApplicationAdapters;
use crate::memo::Modules;

struct Leaf;
struct Reaching(Rc<Leaf>);

fn runtime() -> CqrsRuntime {
    let database = Database::connect(&Config::new("postgres://localhost:1/unused_test")).unwrap();
    CqrsRuntime::new(database, CqrsRuntimeOptions::default())
}

#[tokio::test]
async fn builds_a_module_once_however_many_modules_reach_it() {
    let runtime = runtime();
    let config = AppConfig::for_tests();
    let adapters = test_adapters();
    let modules = Modules::new(
        &runtime,
        Arc::new(FixedClock::new()),
        Arc::new(CryptoFake::new()),
        &config,
        &adapters,
        Arc::new(LogMailer),
    );
    let builds = Cell::new(0);
    let leaf = |modules: &Modules<'_>| {
        modules.get_or_build(|_| {
            builds.set(builds.get() + 1);
            Leaf
        })
    };

    let first = modules.get_or_build(|modules| Reaching(leaf(modules)));
    let second = leaf(&modules);

    assert_eq!(builds.get(), 1);
    assert!(Rc::ptr_eq(&first.0, &second));
}

fn test_adapters() -> ApplicationAdapters {
    ApplicationAdapters {
        issuer_transport: Arc::new(UnreachableIssuer),
        billing_gateway: Arc::new(BillingGatewayFake::new()),
    }
}
