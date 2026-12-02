use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cqrs::{Defect, EventBus, Failure, Saga, SagaRunner};
use pretty_assertions::assert_eq;
use tokio::sync::{Notify, mpsc};

use crate::test_fixtures::{
    Buffered, Log, UseCaseError, UseCaseResult, buffered, entries, note, note_after_commit,
};
use crate::testing::{DriverCall, FailingDriver, PassThroughUnitOfWork};
use crate::{
    EventDispatchedOutsideUnitOfWork, PersistenceUnavailable, RunError, TransactionFailed,
    UnitOfWork, WithUnitOfWork, ambient_handle, in_unit_of_work,
};

#[tokio::test]
async fn run_resolves_the_value_of_the_body_and_commits() {
    let uow = PassThroughUnitOfWork::new();
    let result: Result<_, RunError<()>> = uow.run(async { Ok("committed") }).await;
    assert_eq!(result, Ok("committed"));
    assert_eq!(
        uow.driver().calls(),
        vec![DriverCall::Begin, DriverCall::Commit]
    );
}

#[tokio::test]
async fn a_bare_run_opens_a_transaction_and_a_run_inside_one_opens_a_savepoint() {
    let uow = PassThroughUnitOfWork::new();
    let inner = uow.unit_of_work();
    let result: Result<(), RunError<()>> = uow
        .run(async move { inner.run(async { Ok::<(), ()>(()) }).await.map_err(|_| ()) })
        .await;
    assert!(result.is_ok());
    assert_eq!(
        uow.driver().calls(),
        vec![
            DriverCall::Begin,
            DriverCall::Savepoint(1),
            DriverCall::ReleaseSavepoint(1),
            DriverCall::Commit
        ]
    );
}

#[tokio::test]
async fn a_failed_body_rolls_back_and_comes_back_as_itself() {
    let uow = PassThroughUnitOfWork::new();
    let result: Result<(), _> = uow.run(async { Err("rejected") }).await;
    assert_eq!(result, Err(RunError::Body("rejected")));
    assert_eq!(
        uow.driver().calls(),
        vec![DriverCall::Begin, DriverCall::Rollback]
    );
}

#[tokio::test]
async fn a_caught_nested_failure_rolls_back_only_its_savepoint() {
    let uow = PassThroughUnitOfWork::new();
    let inner = uow.unit_of_work();
    let result: Result<&str, RunError<()>> = uow
        .run(async move {
            let nested: Result<(), _> = inner.run(async { Err("nested") }).await;
            assert_eq!(nested, Err(RunError::Body("nested")));
            Ok("outer committed")
        })
        .await;
    assert_eq!(result, Ok("outer committed"));
    assert_eq!(
        uow.driver().calls(),
        vec![
            DriverCall::Begin,
            DriverCall::Savepoint(1),
            DriverCall::RollbackToSavepoint(1),
            DriverCall::Commit
        ]
    );
}

#[tokio::test]
async fn with_unit_of_work_demotes_a_failed_boundary_to_a_defect() {
    let uow = UnitOfWork::new(FailingDriver(
        TransactionFailed::new("commit rejected").into(),
    ));
    let result: UseCaseResult<()> = uow.with_unit_of_work(async { Ok(()) }).await;
    let defect = result
        .expect_err("failed")
        .as_defect()
        .cloned()
        .expect("a defect");
    assert!(defect.is::<TransactionFailed>());
}

#[tokio::test]
async fn with_unit_of_work_surfaces_an_unavailable_store_as_the_bodys_own_failure() {
    let uow = UnitOfWork::new(FailingDriver(
        PersistenceUnavailable::new("connection lost").into(),
    ));
    let result: UseCaseResult<()> = uow.with_unit_of_work(async { Ok(()) }).await;
    assert_eq!(
        result.expect_err("failed").expected(),
        Some(&UseCaseError::Unavailable(PersistenceUnavailable::new(
            "connection lost"
        )))
    );
}

#[tokio::test]
async fn a_panicking_body_rolls_back_and_becomes_a_defect() {
    let uow = PassThroughUnitOfWork::new();
    let result: UseCaseResult<()> = async { panic!("use case exploded") }
        .with_unit_of_work(&uow)
        .await;
    assert!(matches!(result, Err(Failure::Defect(_))));
    assert_eq!(
        uow.driver().calls(),
        vec![DriverCall::Begin, DriverCall::Rollback]
    );
}

#[tokio::test]
async fn dropping_the_future_mid_body_rolls_the_transaction_back() {
    let uow = PassThroughUnitOfWork::new();
    let abandoned = tokio::time::timeout(
        Duration::from_millis(10),
        uow.with_unit_of_work(async {
            tokio::time::sleep(Duration::from_secs(60)).await;
            UseCaseResult::Ok(())
        }),
    )
    .await;
    assert!(abandoned.is_err());
    tokio::task::yield_now().await;
    assert_eq!(
        uow.driver().calls(),
        vec![DriverCall::Begin, DriverCall::Rollback]
    );
}

#[tokio::test]
async fn the_scopes_handle_is_ambient_inside_and_absent_outside() {
    let uow = PassThroughUnitOfWork::new();
    assert!(!in_unit_of_work());
    assert_eq!(ambient_handle::<u64>(), None);
    let seen: Result<_, RunError<()>> = uow
        .run(async { Ok((in_unit_of_work(), ambient_handle::<u64>())) })
        .await;
    assert_eq!(seen, Ok((true, Some(1))));
}

#[tokio::test]
async fn drains_an_after_commit_event_once_the_scope_that_produced_it_commits() {
    let uow = PassThroughUnitOfWork::new();
    let bus = uow.event_bus();
    let log = Log::default();
    note_after_commit(&bus, "notify", &log);
    let inside_log = Arc::clone(&log);
    let result: UseCaseResult<()> = uow
        .with_unit_of_work(async {
            bus.dispatch(vec![buffered("a")])
                .await
                .map_err(Failure::Defect)?;
            assert_eq!(entries(&inside_log), Vec::<String>::new());
            Ok(())
        })
        .await;
    assert!(result.is_ok());
    assert_eq!(entries(&log), vec!["a"]);
}

#[tokio::test]
async fn discards_buffered_events_when_the_producing_scope_fails() {
    let uow = PassThroughUnitOfWork::new();
    let bus = uow.event_bus();
    let log = Log::default();
    note_after_commit(&bus, "notify", &log);
    let result: UseCaseResult<()> = uow
        .with_unit_of_work(async {
            bus.dispatch(vec![buffered("a")])
                .await
                .map_err(Failure::Defect)?;
            Err(Failure::Expected(UseCaseError::Rejected))
        })
        .await;
    assert!(result.is_err());
    assert_eq!(entries(&log), Vec::<String>::new());
}

#[tokio::test]
async fn a_failed_nested_scope_discards_only_its_own_buffered_events() {
    let uow = PassThroughUnitOfWork::new();
    let bus = uow.event_bus();
    let log = Log::default();
    note_after_commit(&bus, "notify", &log);
    let nested_uow = uow.unit_of_work();
    let nested_bus = bus.clone();
    let result: UseCaseResult<()> = uow
        .with_unit_of_work(async move {
            bus.dispatch(vec![buffered("outer")])
                .await
                .map_err(Failure::Defect)?;
            let nested: UseCaseResult<()> = nested_uow
                .with_unit_of_work(async {
                    nested_bus
                        .dispatch(vec![buffered("nested")])
                        .await
                        .map_err(Failure::Defect)?;
                    Err(Failure::Expected(UseCaseError::Rejected))
                })
                .await;
            assert!(nested.is_err());
            Ok(())
        })
        .await;
    assert!(result.is_ok());
    assert_eq!(entries(&log), vec!["outer"]);
}

#[tokio::test]
async fn each_after_commit_reaction_runs_in_a_unit_of_work_of_its_own_isolated_from_the_producer() {
    let uow = PassThroughUnitOfWork::new();
    let bus = uow.event_bus();
    let log = Log::default();
    bus.subscribe_after_commit("explodes", |_: Buffered| async { Err(Defect::msg("boom")) })
        .expect("subscribed");
    note_after_commit(&bus, "survives", &log);
    let result: UseCaseResult<()> = uow
        .with_unit_of_work(async {
            bus.dispatch(vec![buffered("a")])
                .await
                .map_err(Failure::Defect)
        })
        .await;
    assert!(result.is_ok());
    assert_eq!(entries(&log), vec!["a"]);
    assert_eq!(
        uow.driver().calls(),
        vec![
            DriverCall::Begin,
            DriverCall::Commit,
            DriverCall::Begin,
            DriverCall::Rollback,
            DriverCall::Begin,
            DriverCall::Commit,
        ]
    );
}

#[tokio::test]
async fn one_event_reaches_an_immediate_and_an_after_commit_subscriber_in_that_order() {
    let uow = PassThroughUnitOfWork::new();
    let bus = uow.event_bus();
    let log = Log::default();
    let immediate_log = Arc::clone(&log);
    bus.subscribe(move |_: Buffered| {
        let log = Arc::clone(&immediate_log);
        async move {
            note(&log, format!("immediate:in-tx={}", in_unit_of_work()));
            Ok(())
        }
    });
    let after_log = Arc::clone(&log);
    bus.subscribe_after_commit("after", move |_: Buffered| {
        let log = Arc::clone(&after_log);
        async move {
            note(&log, "after-commit");
            Ok(())
        }
    })
    .expect("subscribed");
    let result: UseCaseResult<()> = uow
        .with_unit_of_work(async {
            bus.dispatch(vec![buffered("a")])
                .await
                .map_err(Failure::Defect)
        })
        .await;
    assert!(result.is_ok());
    assert_eq!(entries(&log), vec!["immediate:in-tx=true", "after-commit"]);
}

#[tokio::test]
async fn an_immediate_subscribers_failure_rolls_the_publisher_back() {
    let uow = PassThroughUnitOfWork::new();
    let bus = uow.event_bus();
    bus.subscribe(|_: Buffered| async { Err(Defect::msg("wallet refused")) });
    let result: UseCaseResult<()> = uow
        .with_unit_of_work(async {
            bus.dispatch(vec![buffered("a")])
                .await
                .map_err(Failure::Defect)
        })
        .await;
    assert!(matches!(result, Err(Failure::Defect(_))));
    assert_eq!(
        uow.driver().calls(),
        vec![DriverCall::Begin, DriverCall::Rollback]
    );
}

#[tokio::test]
async fn finishes_the_after_commit_work_even_when_the_caller_goes_away_partway_through() {
    let uow = PassThroughUnitOfWork::new();
    let bus = uow.event_bus();
    let reacting = Arc::new(Notify::new());
    let reacted = Arc::new(AtomicBool::new(false));
    let (started, finished) = (Arc::clone(&reacting), Arc::clone(&reacted));
    bus.subscribe_after_commit("slow", move |_: Buffered| {
        let (started, finished) = (Arc::clone(&started), Arc::clone(&finished));
        async move {
            started.notify_one();
            tokio::time::sleep(Duration::from_millis(50)).await;
            finished.store(true, Ordering::SeqCst);
            Ok(())
        }
    })
    .expect("subscribed");
    let caller_uow = uow.unit_of_work();
    let caller = tokio::spawn(async move {
        let _: UseCaseResult<()> = caller_uow
            .with_unit_of_work(async {
                bus.dispatch(vec![buffered("a")])
                    .await
                    .map_err(Failure::Defect)
            })
            .await;
    });
    reacting.notified().await;
    caller.abort();
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(reacted.load(Ordering::SeqCst));
}

#[tokio::test]
async fn dispatching_outside_a_unit_of_work_is_a_tagged_defect() {
    let uow = PassThroughUnitOfWork::new();
    let bus = uow.event_bus();
    let defect = bus
        .dispatch(vec![buffered("a")])
        .await
        .expect_err("no scope");
    assert_eq!(
        defect
            .downcast_ref::<EventDispatchedOutsideUnitOfWork>()
            .cloned(),
        Some(EventDispatchedOutsideUnitOfWork {
            tags: vec!["Buffered".to_owned()]
        })
    );
}

#[tokio::test]
async fn a_bus_without_a_sink_is_untouched_by_the_unit_of_work() {
    let uow = PassThroughUnitOfWork::new();
    let bus = EventBus::new();
    let log = Log::default();
    note_after_commit(&bus, "notify", &log);
    let result: UseCaseResult<()> = uow
        .with_unit_of_work(async {
            bus.dispatch(vec![buffered("a")])
                .await
                .map_err(Failure::Defect)
        })
        .await;
    assert!(result.is_ok());
    assert_eq!(entries(&log), vec!["a"]);
}

#[tokio::test]
async fn a_saga_never_sees_the_publishing_unit_of_works_scope() {
    let uow = PassThroughUnitOfWork::new();
    let bus = uow.event_bus();
    let (saw, mut seen) = mpsc::unbounded_channel();
    let observer = Saga::new(
        "ScopeObserver",
        &["Buffered"],
        move |mut events| async move {
            while events.next().await.is_some() {
                let _ = saw.send(in_unit_of_work());
            }
        },
    );
    let _runner = SagaRunner::start(&bus, vec![observer]);
    let result: UseCaseResult<()> = uow
        .with_unit_of_work(async {
            bus.dispatch(vec![buffered("a")])
                .await
                .map_err(Failure::Defect)
        })
        .await;
    assert!(result.is_ok());
    let observed = tokio::time::timeout(Duration::from_secs(2), seen.recv())
        .await
        .expect("in time");
    assert_eq!(observed, Some(false));
}
