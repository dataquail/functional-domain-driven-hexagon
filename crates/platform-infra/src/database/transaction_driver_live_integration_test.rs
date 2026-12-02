use cqrs::{Defect, EventBus, Failure};
use database::{Database, DatabaseFailure};
use pretty_assertions::assert_eq;
use unit_of_work::{PersistenceUnavailable, RunError, UnitOfWork, WithUnitOfWork};

use crate::database::TransactionDriverLive;
use crate::test_fixtures::{
    INNER, MARKER, OUTER, PostCommitTestEvent, emptied, emptied_pooled, insert_user,
    post_commit_event, user_ids,
};

const USERS: &[&str] = &["user.users"];
const NONE: [uuid::Uuid; 0] = [];

fn or_die(result: Result<(), DatabaseFailure>) -> Result<(), Failure<PersistenceUnavailable>> {
    result.map_err(|failure| Failure::Defect(defect(failure)))
}

fn unit_of_work(database: &Database) -> UnitOfWork {
    UnitOfWork::new(TransactionDriverLive::new(database.clone()))
}

fn defect(failure: DatabaseFailure) -> Defect {
    Defect::new(failure)
}

#[tokio::test]
async fn a_nested_run_commits_together_with_the_outer_transaction() {
    let database = emptied(USERS).await;
    let uow = unit_of_work(&database);
    let nested = uow.clone();
    let result: Result<(), RunError<Defect>> = uow
        .run(async {
            insert_user(&database, OUTER).await.map_err(defect)?;
            nested
                .run(async { insert_user(&database, INNER).await.map_err(defect) })
                .await
                .map_err(|error| Defect::msg(error.to_string()))
        })
        .await;
    assert!(result.is_ok());
    assert_eq!(user_ids(&database).await, [OUTER, INNER]);
}

#[tokio::test]
async fn a_failure_after_a_nested_run_rolls_back_the_nested_write_too() {
    let database = emptied(USERS).await;
    let uow = unit_of_work(&database);
    let nested = uow.clone();
    let result: Result<(), RunError<Defect>> = uow
        .run(async {
            insert_user(&database, OUTER).await.map_err(defect)?;
            nested
                .run(async { insert_user(&database, INNER).await.map_err(defect) })
                .await
                .map_err(|error| Defect::msg(error.to_string()))?;
            Err(Defect::msg("boom"))
        })
        .await;
    assert!(result.is_err());
    assert_eq!(user_ids(&database).await, NONE);
}

#[tokio::test]
async fn a_caught_nested_failure_rolls_back_only_the_savepoint_while_the_outer_commits() {
    let database = emptied(USERS).await;
    let uow = unit_of_work(&database);
    let nested = uow.clone();
    let result: Result<(), RunError<Defect>> = uow
        .run(async {
            insert_user(&database, OUTER).await.map_err(defect)?;
            let inner: Result<(), RunError<&str>> = nested
                .run(async {
                    insert_user(&database, INNER).await.map_err(|_| "insert")?;
                    Err("nested boom")
                })
                .await;
            assert_eq!(inner, Err(RunError::Body("nested boom")));
            Ok(())
        })
        .await;
    assert!(result.is_ok());
    assert_eq!(user_ids(&database).await, [OUTER]);
}

#[tokio::test]
async fn statements_inside_with_unit_of_work_join_its_transaction_and_roll_back_with_it() {
    let database = emptied(USERS).await;
    let policy_view = database.clone();
    let uow = unit_of_work(&database);
    let nested = uow.clone();
    let outside = Database::connect(&database::testing::test_database_config()).unwrap();

    let result: Result<(), Failure<PersistenceUnavailable>> = async {
        or_die(insert_user(&database, OUTER).await)?;
        let in_savepoint = async { or_die(insert_user(&database, INNER).await) }
            .with_unit_of_work(&nested)
            .await;
        assert!(in_savepoint.is_ok());
        assert!(policy_view.in_transaction());
        assert_eq!(user_ids(&policy_view).await, [OUTER, INNER]);
        assert_eq!(user_ids(&outside).await, NONE);
        Err(Failure::Defect(Defect::msg("roll everything back")))
    }
    .with_unit_of_work(&uow)
    .await;

    assert!(result.is_err());
    assert_eq!(user_ids(&database).await, NONE);
    outside.close();
}

#[tokio::test]
async fn persistence_unavailable_at_begin_surfaces_as_the_use_cases_own_failure() {
    let unreachable = Database::connect(
        &database::Config::new("postgres://postgres:postgres@127.0.0.1:1/rust_platform_test")
            .ssl(false),
    )
    .unwrap();
    let uow = unit_of_work(&unreachable);
    let result: Result<(), Failure<PersistenceUnavailable>> =
        async { Ok(()) }.with_unit_of_work(&uow).await;
    assert!(matches!(result, Err(Failure::Expected(_))));
}

fn bus_for(uow: &UnitOfWork) -> EventBus {
    uow.event_bus_builder().build()
}

fn subscribe_marker(bus: &EventBus, database: &Database) {
    let database = database.clone();
    bus.subscribe_after_commit("test.marker", move |_: PostCommitTestEvent| {
        let database = database.clone();
        async move { insert_user(&database, MARKER).await.map_err(defect) }
    })
    .unwrap();
}

#[tokio::test]
async fn drains_a_buffered_after_commit_handler_once_the_producer_commits() {
    let database = emptied(USERS).await;
    let uow = unit_of_work(&database);
    let bus = bus_for(&uow);
    subscribe_marker(&bus, &database);

    let result: Result<(), RunError<Defect>> = uow
        .run(async {
            insert_user(&database, OUTER).await.map_err(defect)?;
            bus.dispatch(vec![post_commit_event()]).await
        })
        .await;

    assert!(result.is_ok());
    assert_eq!(user_ids(&database).await, [OUTER, MARKER]);
}

#[tokio::test]
async fn a_failing_after_commit_handler_does_not_roll_back_the_producer() {
    let database = emptied(USERS).await;
    let uow = unit_of_work(&database);
    let bus = bus_for(&uow);
    bus.subscribe_after_commit("test.failing", |_: PostCommitTestEvent| async {
        Err(Defect::msg("integration handler boom"))
    })
    .unwrap();

    let result: Result<(), RunError<Defect>> = uow
        .run(async {
            insert_user(&database, OUTER).await.map_err(defect)?;
            bus.dispatch(vec![post_commit_event()]).await
        })
        .await;

    assert!(result.is_ok());
    assert_eq!(user_ids(&database).await, [OUTER]);
}

#[tokio::test]
async fn a_producer_rollback_discards_the_buffered_events() {
    let database = emptied(USERS).await;
    let uow = unit_of_work(&database);
    let bus = bus_for(&uow);
    subscribe_marker(&bus, &database);

    let result: Result<(), RunError<Defect>> = uow
        .run(async {
            insert_user(&database, OUTER).await.map_err(defect)?;
            bus.dispatch(vec![post_commit_event()]).await?;
            Err(Defect::msg("producer boom"))
        })
        .await;

    assert!(result.is_err());
    assert_eq!(user_ids(&database).await, NONE);
}

#[tokio::test]
async fn a_rolled_back_savepoint_discards_the_events_it_buffered() {
    let database = emptied(USERS).await;
    let uow = unit_of_work(&database);
    let nested = uow.clone();
    let bus = bus_for(&uow);
    subscribe_marker(&bus, &database);

    let result: Result<(), RunError<Defect>> = uow
        .run(async {
            insert_user(&database, OUTER).await.map_err(defect)?;
            let inner: Result<(), RunError<Defect>> = nested
                .run(async {
                    bus.dispatch(vec![post_commit_event()]).await?;
                    Err(Defect::msg("savepoint boom"))
                })
                .await;
            assert!(inner.is_err());
            Ok(())
        })
        .await;

    assert!(result.is_ok());
    assert_eq!(user_ids(&database).await, [OUTER]);
}

#[tokio::test]
async fn behind_a_pooler_repeats_a_statement_without_a_named_prepared_statement() {
    let database = emptied_pooled(USERS).await;
    for _ in 0..3 {
        assert_eq!(user_ids(&database).await, NONE);
    }
}

#[tokio::test]
async fn behind_a_pooler_commits_a_unit_of_work_with_a_nested_savepoint() {
    let database = emptied_pooled(USERS).await;
    let uow = unit_of_work(&database);
    let nested = uow.clone();
    let result: Result<(), RunError<Defect>> = uow
        .run(async {
            insert_user(&database, OUTER).await.map_err(defect)?;
            nested
                .run(async { insert_user(&database, INNER).await.map_err(defect) })
                .await
                .map_err(|error| Defect::msg(error.to_string()))
        })
        .await;
    assert!(result.is_ok());
    assert_eq!(user_ids(&database).await, [OUTER, INNER]);
}

#[tokio::test]
async fn behind_a_pooler_runs_concurrent_statements_on_its_two_connections() {
    let database = emptied_pooled(USERS).await;
    let counts = futures::future::join_all((0..4).map(|_| user_ids(&database))).await;
    assert_eq!(counts, vec![NONE.to_vec(); 4]);
}
