use cqrs::{
    BusOptions, Dispatcher, DispatcherOptions, Message, NoFailure, Read, WiringError, Write,
    handler, handlers_of,
};
use database::{Config, Database};
use pretty_assertions::assert_eq;
use serde::{Deserialize, Serialize};
use unit_of_work::EventDispatchedOutsideUnitOfWork;

use crate::cqrs_runtime::{CqrsRuntime, CqrsRuntimeOptions};
use crate::test_fixtures::post_commit_event;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Greet {
    name: String,
}

impl Message for Greet {
    type Side = Write;
    const TAG: &'static str = "Greet";
    type Success = String;
    type Failure = NoFailure;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Wave;

impl Message for Wave {
    type Side = Write;
    const TAG: &'static str = "Wave";
    type Success = ();
    type Failure = NoFailure;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CanGreet;

impl Message for CanGreet {
    type Side = Read;
    const TAG: &'static str = "CanGreet";
    type Success = bool;
    type Failure = NoFailure;
}

cqrs::command_group! {
    pub struct GreetCommands;
    pub struct GreetCommandHandlers { greet: Greet }
}

cqrs::command_group! {
    pub struct WaveCommands;
    pub struct WaveCommandHandlers { wave: Wave }
}

cqrs::command_group! {
    pub struct AlsoGreetCommands;
    pub struct AlsoGreetCommandHandlers { greet: Greet }
}

cqrs::query_group! {
    pub struct GreetPolicyQueries;
    pub struct GreetPolicyQueryHandlers { can_greet: CanGreet }
}

fn runtime() -> CqrsRuntime {
    let database =
        Database::connect(&Config::new("postgres://unused@127.0.0.1:1/unused_test").ssl(false))
            .unwrap();
    CqrsRuntime::new(database, CqrsRuntimeOptions::default())
}

fn greet_dispatcher() -> Dispatcher<GreetCommands> {
    Dispatcher::new(
        handlers_of(GreetCommandHandlers {
            greet: handler(|command: Greet| async move { Ok(format!("hello {}", command.name)) }),
        }),
        DispatcherOptions::new(),
    )
}

fn also_greet_dispatcher() -> Dispatcher<AlsoGreetCommands> {
    Dispatcher::new(
        handlers_of(AlsoGreetCommandHandlers {
            greet: handler(|_: Greet| async { Ok(String::new()) }),
        }),
        DispatcherOptions::new(),
    )
}

fn policy_dispatcher() -> Dispatcher<GreetPolicyQueries> {
    Dispatcher::new(
        handlers_of(GreetPolicyQueryHandlers {
            can_greet: handler(|_: CanGreet| async { Ok(true) }),
        }),
        DispatcherOptions::new(),
    )
}

#[tokio::test]
async fn routes_a_command_to_the_module_that_owns_its_tag() {
    let runtime = runtime();
    let bus = runtime
        .command_bus(
            [greet_dispatcher().table()],
            BusOptions::new().declared_in::<GreetCommands>(),
        )
        .unwrap();
    let greeting = bus
        .execute(Greet {
            name: "ada".to_owned(),
        })
        .await;
    assert_eq!(greeting.ok(), Some("hello ada".to_owned()));
}

#[test]
fn refuses_to_build_when_a_declared_group_is_never_merged() {
    let refused = runtime().command_bus(
        [greet_dispatcher().table()],
        BusOptions::new()
            .declared_in::<GreetCommands>()
            .declared_in::<WaveCommands>(),
    );
    assert!(matches!(
        refused,
        Err(WiringError::UnroutableTags(unroutable)) if unroutable.tags == ["Wave"]
    ));
}

#[test]
fn refuses_two_modules_claiming_one_tag() {
    let refused = runtime().command_bus(
        [greet_dispatcher().table(), also_greet_dispatcher().table()],
        BusOptions::new(),
    );
    assert!(matches!(
        refused,
        Err(WiringError::DuplicateDispatchTag(duplicate)) if duplicate.tag == "Greet"
    ));
}

#[tokio::test]
async fn a_policy_query_group_routes_without_being_declared() {
    let bus = runtime()
        .query_bus([policy_dispatcher().table()], BusOptions::new())
        .unwrap();
    assert_eq!(bus.execute(CanGreet).await.ok(), Some(true));
}

#[tokio::test]
async fn the_event_bus_is_bound_to_the_unit_of_work() {
    let runtime = runtime();
    let dispatched = runtime
        .event_bus()
        .dispatch(vec![post_commit_event()])
        .await;
    let defect = dispatched.err().unwrap();
    assert!(defect.is::<EventDispatchedOutsideUnitOfWork>());
}
