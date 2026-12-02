use std::sync::Arc;
use std::time::Duration;

use cqrs::{Defect, EventBus, Failure, UnhandledFailureKind, make_unhandled_failures};
use pretty_assertions::assert_eq;

use crate::test_fixtures::{
    Buffered, Log, UseCaseError, UseCaseResult, buffered, entries, note, unwatched,
};
use crate::testing::{InMemoryDeliveryLedger, InMemoryDriver, Phase, RecordingTransport};
use crate::{
    DeliveryOutcome, UnitOfWork, deliver_once, in_unit_of_work, make_durable_unit_of_work,
};

struct Harness {
    uow: UnitOfWork,
    bus: EventBus,
    transport: Arc<RecordingTransport>,
    log: Log,
}

fn harness_with(transport: RecordingTransport) -> Harness {
    let transport = Arc::new(transport);
    let uow = make_durable_unit_of_work(Arc::new(InMemoryDriver::new()), transport.clone());
    let bus = uow.event_bus_builder().build();
    let log = Log::default();
    let handler_log = Arc::clone(&log);
    bus.subscribe_after_commit("notify", move |event: Buffered| {
        let log = Arc::clone(&handler_log);
        async move {
            note(
                &log,
                format!("handled:{}:in-tx={}", event.value, in_unit_of_work()),
            );
            Ok(())
        }
    })
    .expect("subscribed");
    Harness {
        uow,
        bus,
        transport,
        log,
    }
}

fn harness() -> Harness {
    harness_with(RecordingTransport::new())
}

async fn publish(harness: &Harness, events: Vec<cqrs::AnyEvent>) -> UseCaseResult<()> {
    let bus = harness.bus.clone();
    harness
        .uow
        .with_unit_of_work(async move { bus.dispatch(events).await.map_err(Failure::Defect) })
        .await
}

#[tokio::test]
async fn enqueues_inside_the_transaction_and_flushes_after_it_commits_running_nothing_in_process() {
    let harness = harness();
    publish(&harness, vec![buffered("a")])
        .await
        .expect("published");
    let enqueued = harness.transport.enqueued();
    let flushed = harness.transport.flushed();
    assert_eq!(
        enqueued.iter().map(|(phase, _)| *phase).collect::<Vec<_>>(),
        vec![Phase::InTransaction]
    );
    assert_eq!(
        flushed.iter().map(|(phase, _)| *phase).collect::<Vec<_>>(),
        vec![Phase::AfterCommit]
    );
    assert_eq!(flushed[0].1, enqueued[0].1);
    assert_eq!(entries(&harness.log), Vec::<String>::new());
}

#[tokio::test]
async fn never_flushes_what_a_failed_unit_of_work_enqueued() {
    let harness = harness();
    let bus = harness.bus.clone();
    let result: UseCaseResult<()> = harness
        .uow
        .with_unit_of_work(async move {
            bus.dispatch(vec![buffered("a")])
                .await
                .map_err(Failure::Defect)?;
            Err(Failure::Expected(UseCaseError::Rejected))
        })
        .await;
    assert!(result.is_err());
    assert_eq!(harness.transport.enqueued().len(), 1);
    assert_eq!(harness.transport.flushed().len(), 0);
}

#[tokio::test]
async fn drops_a_rolled_back_savepoints_envelopes_and_flushes_the_rest() {
    let harness = harness();
    let (bus, nested_bus, nested_uow) = (
        harness.bus.clone(),
        harness.bus.clone(),
        harness.uow.clone(),
    );
    let result: UseCaseResult<()> = harness
        .uow
        .with_unit_of_work(async move {
            bus.dispatch(vec![buffered("kept")])
                .await
                .map_err(Failure::Defect)?;
            let _: UseCaseResult<()> = nested_uow
                .with_unit_of_work(async {
                    nested_bus
                        .dispatch(vec![buffered("undone")])
                        .await
                        .map_err(Failure::Defect)?;
                    Err(Failure::Expected(UseCaseError::Rejected))
                })
                .await;
            Ok(())
        })
        .await;
    assert!(result.is_ok());
    let payloads: Vec<_> = harness
        .transport
        .flushed()
        .into_iter()
        .map(|(_, envelope)| envelope.payload)
        .collect();
    assert_eq!(
        payloads,
        vec![serde_json::json!({ "_tag": "Buffered", "value": "kept" })]
    );
}

#[tokio::test]
async fn writes_nothing_for_a_dispatch_no_after_commit_subscription_answers() {
    let harness = harness();
    publish(&harness, vec![unwatched("a")])
        .await
        .expect("published");
    assert_eq!(harness.transport.enqueued().len(), 0);
    assert_eq!(harness.transport.flushed().len(), 0);
}

#[tokio::test]
async fn still_broadcasts_to_stream_consumers_after_commit() {
    let harness = harness();
    let mut stream = harness.bus.stream(&["Buffered", "Unwatched"]);
    publish(&harness, vec![buffered("a"), unwatched("b")])
        .await
        .expect("published");
    let mut tags = Vec::new();
    for _ in 0..2 {
        let event = tokio::time::timeout(Duration::from_secs(2), stream.next())
            .await
            .expect("in time")
            .expect("an event");
        tags.push(event.tag());
    }
    assert_eq!(tags, vec!["Buffered", "Unwatched"]);
}

#[tokio::test]
async fn a_failed_flush_is_isolated_and_reported_and_the_publisher_still_succeeds() {
    let failures = make_unhandled_failures();
    let mut reported = failures.subscribe();
    let transport = Arc::new(RecordingTransport::failing_flush("queue down"));
    let uow = make_durable_unit_of_work(Arc::new(InMemoryDriver::new()), transport);
    let bus = uow.event_bus_builder().unhandled_failures(failures).build();
    bus.subscribe_after_commit("notify", |_: Buffered| async { Ok(()) })
        .expect("subscribed");
    let result: UseCaseResult<&str> = uow
        .with_unit_of_work(async {
            bus.dispatch(vec![buffered("a")])
                .await
                .map_err(Failure::Defect)?;
            Ok("ok")
        })
        .await;
    assert_eq!(result.ok(), Some("ok"));
    let failure = reported.try_recv().expect("reported");
    assert_eq!(
        (failure.source.as_str(), failure.kind),
        ("DurableTransport", UnhandledFailureKind::AfterCommitFlush)
    );
}

#[tokio::test]
async fn deliver_once_runs_a_redelivered_envelopes_handler_once_inside_its_own_unit_of_work() {
    let harness = harness();
    let ledger = InMemoryDeliveryLedger::new();
    publish(&harness, vec![buffered("a")])
        .await
        .expect("published");
    let envelope = harness.transport.flushed().remove(0).1;
    let first = deliver_once(&harness.bus, &harness.uow, &ledger, &envelope).await;
    let second = deliver_once(&harness.bus, &harness.uow, &ledger, &envelope).await;
    assert!(matches!(first, DeliveryOutcome::Delivered));
    assert!(matches!(second, DeliveryOutcome::AlreadyDelivered));
    assert_eq!(entries(&harness.log), vec!["handled:a:in-tx=true"]);
}

#[tokio::test]
async fn deliver_once_acks_an_unknown_subscription_and_retries_a_failure() {
    let harness = harness();
    let ledger = InMemoryDeliveryLedger::new();
    harness
        .bus
        .subscribe_after_commit("explodes", |_: Buffered| async { Err(Defect::msg("boom")) })
        .expect("subscribed");
    let envelopes = harness.bus.envelop(&[buffered("a")]).expect("sealed");
    let failing = envelopes
        .iter()
        .find(|envelope| envelope.handler == "explodes")
        .expect("addressed");
    let failed = deliver_once(&harness.bus, &harness.uow, &ledger, failing).await;
    assert!(matches!(failed, DeliveryOutcome::Failed(_)));
    assert!(!failed.should_ack());

    let mut stranded = failing.clone();
    stranded.handler = "renamed".to_owned();
    let unknown = deliver_once(&harness.bus, &harness.uow, &ledger, &stranded).await;
    assert!(matches!(unknown, DeliveryOutcome::UnknownSubscription));
    assert!(unknown.should_ack());
}
