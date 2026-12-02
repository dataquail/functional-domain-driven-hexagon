use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use cqrs::Defect;
use database::Database;
use database::rows::EventOutboxRow;
use pretty_assertions::assert_eq;
use unit_of_work::{DeliveryOutcome, RunError, deliver_once};

use crate::cqrs_runtime::{CqrsRuntime, CqrsRuntimeOptions};
use crate::events::to_envelope;
use crate::test_fixtures::{
    OUTER, PostCommitTestEvent, emptied, insert_user, post_commit_event, user_ids,
};

const TABLES: &[&str] = &[
    "platform.event_outbox",
    "platform.event_deliveries",
    "user.users",
];

async fn outbox_rows(database: &Database) -> Vec<EventOutboxRow> {
    database
        .rows(
            "SELECT * FROM platform.event_outbox ORDER BY occurred_at",
            &[],
        )
        .await
        .unwrap()
}

struct Probe {
    runs: Arc<AtomicUsize>,
    failing: Arc<AtomicBool>,
}

fn subscribe(runtime: &CqrsRuntime, failing: bool) -> Probe {
    let probe = Probe {
        runs: Arc::new(AtomicUsize::new(0)),
        failing: Arc::new(AtomicBool::new(failing)),
    };
    let (runs, failing) = (Arc::clone(&probe.runs), Arc::clone(&probe.failing));
    runtime
        .event_bus()
        .subscribe_after_commit("test.outboxProbe", move |_: PostCommitTestEvent| {
            let (runs, failing) = (Arc::clone(&runs), Arc::clone(&failing));
            async move {
                if failing.load(Ordering::SeqCst) {
                    return Err(Defect::msg("consumer down"));
                }
                runs.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        })
        .unwrap();
    probe
}

async fn publish(runtime: &CqrsRuntime, then_fail: bool) -> Result<(), RunError<Defect>> {
    let database = runtime.database().clone();
    let bus = runtime.event_bus().clone();
    runtime
        .unit_of_work()
        .run(async move {
            insert_user(&database, OUTER).await.map_err(Defect::new)?;
            bus.dispatch(vec![post_commit_event()]).await?;
            if then_fail {
                return Err(Defect::msg("publisher boom"));
            }
            Ok(())
        })
        .await
}

#[tokio::test]
async fn commits_the_outbox_row_with_the_publisher_and_delivers_it_once_however_often_it_arrives() {
    let database = emptied(TABLES).await;
    let runtime = CqrsRuntime::new(database.clone(), CqrsRuntimeOptions::default());
    let probe = subscribe(&runtime, false);

    publish(&runtime, false).await.unwrap();

    let rows = outbox_rows(&database).await;
    assert_eq!(
        rows.iter()
            .map(|row| (
                row.tag.as_str(),
                row.handler.as_str(),
                row.attempts,
                row.relayed_at.is_some()
            ))
            .collect::<Vec<_>>(),
        [("PostCommitTestEvent", "test.outboxProbe", 1, true)]
    );
    assert_eq!(probe.runs.load(Ordering::SeqCst), 1);

    let envelope = to_envelope(rows[0].clone());
    for _ in 0..2 {
        let outcome = deliver_once(
            runtime.event_bus(),
            runtime.unit_of_work(),
            &*runtime.delivery_ledger(),
            &envelope,
        )
        .await;
        assert!(matches!(outcome, DeliveryOutcome::AlreadyDelivered));
    }
    assert_eq!(probe.runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn leaves_a_failed_delivery_for_the_sweeper_which_delivers_it_once_the_consumer_recovers() {
    let database = emptied(TABLES).await;
    let runtime = CqrsRuntime::new(database.clone(), CqrsRuntimeOptions::default());
    let probe = subscribe(&runtime, true);

    publish(&runtime, false).await.unwrap();

    let failed = outbox_rows(&database).await;
    assert_eq!(
        failed
            .iter()
            .map(|row| (row.attempts, row.relayed_at.is_some()))
            .collect::<Vec<_>>(),
        [(1, false)]
    );

    probe.failing.store(false, Ordering::SeqCst);
    assert_eq!(runtime.sweep_outbox(Duration::ZERO).await.unwrap(), 1);

    let swept = outbox_rows(&database).await;
    assert_eq!(
        swept
            .iter()
            .map(|row| (row.attempts, row.relayed_at.is_some()))
            .collect::<Vec<_>>(),
        [(2, true)]
    );
    assert_eq!(probe.runs.load(Ordering::SeqCst), 1);
    assert_eq!(runtime.sweep_outbox(Duration::ZERO).await.unwrap(), 0);
}

#[tokio::test]
async fn the_sweeper_leaves_a_row_younger_than_its_staleness_alone() {
    let database = emptied(TABLES).await;
    let runtime = CqrsRuntime::new(database.clone(), CqrsRuntimeOptions::default());
    subscribe(&runtime, true);

    publish(&runtime, false).await.unwrap();

    assert_eq!(
        runtime.sweep_outbox(Duration::from_secs(60)).await.unwrap(),
        0
    );
}

#[tokio::test]
async fn writes_no_outbox_row_for_an_event_no_after_commit_subscription_answers() {
    let database = emptied(TABLES).await;
    let runtime = CqrsRuntime::new(database.clone(), CqrsRuntimeOptions::default());

    publish(&runtime, false).await.unwrap();

    assert_eq!(user_ids(&database).await, [OUTER]);
    assert_eq!(outbox_rows(&database).await, []);
}

#[tokio::test]
async fn a_publisher_that_rolls_back_takes_its_outbox_row_with_it() {
    let database = emptied(TABLES).await;
    let runtime = CqrsRuntime::new(database.clone(), CqrsRuntimeOptions::default());
    let probe = subscribe(&runtime, false);

    assert!(publish(&runtime, true).await.is_err());

    assert_eq!(outbox_rows(&database).await, []);
    assert_eq!(probe.runs.load(Ordering::SeqCst), 0);
}
