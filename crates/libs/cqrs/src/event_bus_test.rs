use std::sync::{Arc, Mutex};

use futures::future::BoxFuture;
use pretty_assertions::assert_eq;

use crate::test_fixtures::{Issued, Logged, issued, logged};
use crate::testing::RecordingEventBus;
use crate::{
    AnyEvent, Defect, DeferralSink, DeliveryFailure, DuplicateSubscriptionName, EventBus,
    EventResult, Reaction, ReactionBoundary, UndeliverableReason, UnhandledFailureKind,
    make_unhandled_failures,
};

type Log = Arc<Mutex<Vec<String>>>;

fn note(log: &Log, entry: impl Into<String>) {
    log.lock().expect("log").push(entry.into());
}

fn entries(log: &Log) -> Vec<String> {
    log.lock().expect("log").clone()
}

struct RecordingSink {
    log: Log,
    deferred: Mutex<Vec<AnyEvent>>,
}

impl DeferralSink for RecordingSink {
    fn defer<'a>(&'a self, _: &'a EventBus, events: &'a [AnyEvent]) -> BoxFuture<'a, EventResult> {
        Box::pin(async move {
            note(&self.log, format!("deferred:{}", events.len()));
            self.deferred
                .lock()
                .expect("deferred")
                .extend(events.iter().cloned());
            Ok(())
        })
    }
}

#[tokio::test]
async fn runs_every_immediate_subscriber_in_registration_order() {
    let bus = EventBus::new();
    let log = Log::default();
    for name in ["first", "second"] {
        let log = Arc::clone(&log);
        bus.subscribe(move |event: Issued| {
            let log = Arc::clone(&log);
            async move {
                note(&log, format!("{name}:{}", event.id));
                Ok(())
            }
        });
    }
    bus.dispatch(vec![issued("a")]).await.expect("dispatched");
    assert_eq!(entries(&log), vec!["first:a", "second:a"]);
}

#[tokio::test]
async fn an_immediate_subscribers_failure_fails_the_publisher() {
    let bus = EventBus::new();
    bus.subscribe(|_: Issued| async { Err(Defect::msg("wallet refused")) });
    let result = bus.dispatch(vec![issued("a")]).await;
    assert_eq!(
        result.err().map(|d| d.to_string()),
        Some("wallet refused".to_owned())
    );
}

#[tokio::test]
async fn an_immediate_subscribers_panic_fails_the_publisher_as_a_defect() {
    let bus = EventBus::new();
    bus.subscribe(|_: Issued| async { panic!("subscriber exploded") });
    assert!(bus.dispatch(vec![issued("a")]).await.is_err());
}

#[tokio::test]
async fn hands_events_to_the_sink_before_any_immediate_handler_and_runs_no_after_commit_one() {
    let log = Log::default();
    let sink = Arc::new(RecordingSink {
        log: Arc::clone(&log),
        deferred: Mutex::default(),
    });
    let bus = EventBus::builder().deferral_sink(sink.clone()).build();
    let immediate_log = Arc::clone(&log);
    bus.subscribe(move |_: Issued| {
        let log = Arc::clone(&immediate_log);
        async move {
            note(&log, "immediate");
            Ok(())
        }
    });
    let after_log = Arc::clone(&log);
    bus.subscribe_after_commit("notify", move |_: Issued| {
        let log = Arc::clone(&after_log);
        async move {
            note(&log, "after-commit");
            Ok(())
        }
    })
    .expect("subscribed");
    bus.dispatch(vec![issued("a")]).await.expect("dispatched");
    assert_eq!(entries(&log), vec!["deferred:1", "immediate"]);
    assert_eq!(sink.deferred.lock().expect("deferred").len(), 1);
}

#[tokio::test]
async fn with_no_sink_runs_after_commit_handlers_at_the_end_after_the_immediate_ones() {
    let bus = EventBus::new();
    let log = Log::default();
    let after_log = Arc::clone(&log);
    bus.subscribe_after_commit("notify", move |_: Issued| {
        let log = Arc::clone(&after_log);
        async move {
            note(&log, "after-commit");
            Ok(())
        }
    })
    .expect("subscribed");
    let immediate_log = Arc::clone(&log);
    bus.subscribe(move |_: Issued| {
        let log = Arc::clone(&immediate_log);
        async move {
            note(&log, "immediate");
            Ok(())
        }
    });
    bus.dispatch(vec![issued("a")]).await.expect("dispatched");
    assert_eq!(entries(&log), vec!["immediate", "after-commit"]);
}

#[tokio::test]
async fn isolates_an_after_commit_failure_and_reports_it_under_its_name() {
    let failures = make_unhandled_failures();
    let mut reported = failures.subscribe();
    let bus = EventBus::builder().unhandled_failures(failures).build();
    let log = Log::default();
    bus.subscribe_after_commit("explodes", |_: Issued| async { Err(Defect::msg("boom")) })
        .expect("subscribed");
    let survivor_log = Arc::clone(&log);
    bus.subscribe_after_commit("survives", move |event: Issued| {
        let log = Arc::clone(&survivor_log);
        async move {
            note(&log, event.id);
            Ok(())
        }
    })
    .expect("subscribed");
    assert!(bus.dispatch(vec![issued("a")]).await.is_ok());
    assert_eq!(entries(&log), vec!["a"]);
    let failure = reported.try_recv().expect("reported");
    assert_eq!(
        (
            failure.source.as_str(),
            failure.kind,
            failure.event_tag.as_deref()
        ),
        (
            "explodes",
            UnhandledFailureKind::AfterCommitHandler,
            Some("Issued")
        )
    );
}

#[tokio::test]
async fn refuses_a_second_after_commit_subscription_to_one_event_under_the_same_name() {
    let bus = EventBus::new();
    bus.subscribe_after_commit("notify", |_: Issued| async { Ok(()) })
        .expect("first");
    let second = bus.subscribe_after_commit("notify", |_: Issued| async { Ok(()) });
    assert_eq!(
        second.err(),
        Some(DuplicateSubscriptionName {
            tag: "Issued".to_owned(),
            name: "notify".to_owned()
        })
    );
    assert!(
        bus.subscribe_after_commit("notify", |_: Logged| async { Ok(()) })
            .is_ok()
    );
}

#[tokio::test]
async fn a_stream_receives_only_its_tags_and_only_while_subscribed() {
    let bus = EventBus::new();
    let mut issued_only = bus.stream(&["Issued"]);
    bus.dispatch(vec![logged("x"), issued("a")])
        .await
        .expect("dispatched");
    let received = issued_only.next().await.expect("an event");
    assert_eq!(
        received.downcast_ref::<Issued>().map(|e| e.id.as_str()),
        Some("a")
    );
    drop(issued_only);
    bus.broadcast(&[issued("b")]);
}

#[tokio::test]
async fn drain_runs_every_after_commit_handler_inside_the_boundary_it_is_given() {
    let bus = EventBus::new();
    for name in ["one", "two"] {
        bus.subscribe_after_commit(name, |_: Issued| async { Ok(()) })
            .expect("subscribed");
    }
    let log = Log::default();
    let boundary_log = Arc::clone(&log);
    let boundary: ReactionBoundary = Arc::new(move |reaction: Reaction| {
        let log = Arc::clone(&boundary_log);
        Box::pin(async move {
            note(&log, "open");
            let result = reaction.await;
            note(&log, "close");
            result
        })
    });
    bus.drain(&[issued("a")], Some(&boundary)).await;
    assert_eq!(entries(&log), vec!["open", "close", "open", "close"]);
}

#[tokio::test]
async fn drain_isolates_a_boundary_that_fails_around_a_handler() {
    let failures = make_unhandled_failures();
    let mut reported = failures.subscribe();
    let bus = EventBus::builder().unhandled_failures(failures).build();
    bus.subscribe_after_commit("notify", |_: Issued| async { Ok(()) })
        .expect("subscribed");
    let boundary: ReactionBoundary =
        Arc::new(|_: Reaction| Box::pin(async { Err(Defect::msg("cannot open")) }));
    bus.drain(&[issued("a")], Some(&boundary)).await;
    assert_eq!(
        reported.try_recv().map(|f| f.source).ok(),
        Some("notify".to_owned())
    );
}

#[test]
fn envelop_seals_one_envelope_per_subscription_sharing_the_events_id() {
    let bus = EventBus::new();
    for name in ["first", "second"] {
        bus.subscribe_after_commit(name, |_: Issued| async { Ok(()) })
            .expect("subscribed");
    }
    let envelopes = bus
        .envelop(&[issued("a"), issued("b"), logged("c")])
        .expect("sealed");
    let handlers: Vec<_> = envelopes.iter().map(|e| e.handler.as_str()).collect();
    assert_eq!(handlers, vec!["first", "second", "first", "second"]);
    assert_eq!(envelopes[0].event_id, envelopes[1].event_id);
    assert_ne!(envelopes[0].event_id, envelopes[2].event_id);
    assert_eq!(
        envelopes[0].payload,
        serde_json::json!({ "_tag": "Issued", "id": "a" })
    );
}

#[test]
fn an_envelope_round_trips_through_json_in_the_ts_field_names() {
    let bus = EventBus::new();
    bus.subscribe_after_commit("notify", |_: Issued| async { Ok(()) })
        .expect("subscribed");
    let envelope = bus.envelop(&[issued("a")]).expect("sealed").remove(0);
    let json = serde_json::to_value(&envelope).expect("encodes");
    let mut keys: Vec<_> = json.as_object().expect("object").keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        vec!["eventId", "handler", "occurredAt", "payload", "tag"]
    );
    let back: crate::Envelope = serde_json::from_value(json).expect("decodes");
    assert_eq!(back, envelope);
}

#[tokio::test]
async fn deliver_runs_only_the_addressed_subscription_with_the_decoded_event() {
    let bus = EventBus::new();
    let log = Log::default();
    for name in ["first", "second"] {
        let log = Arc::clone(&log);
        bus.subscribe_after_commit(name, move |event: Issued| {
            let log = Arc::clone(&log);
            async move {
                note(&log, format!("{name}:{}", event.id));
                Ok(())
            }
        })
        .expect("subscribed");
    }
    let envelopes = bus.envelop(&[issued("a")]).expect("sealed");
    let value = bus
        .deliver(&envelopes[1], |reaction| async move {
            reaction.await?;
            Ok("committed")
        })
        .await
        .expect("delivered");
    assert_eq!(value, "committed");
    assert_eq!(entries(&log), vec!["second:a"]);
}

#[tokio::test]
async fn deliver_fails_an_envelope_no_subscription_answers_or_whose_payload_no_longer_decodes() {
    let bus = EventBus::new();
    bus.subscribe_after_commit("notify", |_: Issued| async { Ok(()) })
        .expect("subscribed");
    let mut envelope = bus.envelop(&[issued("a")]).expect("sealed").remove(0);

    let mut renamed = envelope.clone();
    renamed.handler = "gone".to_owned();
    let unknown = bus.deliver(&renamed, |reaction| reaction).await;
    assert!(matches!(
        unknown,
        Err(DeliveryFailure::Undeliverable(ref u)) if u.reason == UndeliverableReason::UnknownSubscription
    ));

    envelope.payload = serde_json::json!({ "_tag": "Issued" });
    let undecodable = bus.deliver(&envelope, |reaction| reaction).await;
    assert!(matches!(
        undecodable,
        Err(DeliveryFailure::Undeliverable(ref u)) if u.reason == UndeliverableReason::UndecodablePayload
    ));
}

#[tokio::test]
async fn deliver_returns_a_failing_handlers_defect_and_reports_it_under_its_name() {
    let failures = make_unhandled_failures();
    let mut reported = failures.subscribe();
    let bus = EventBus::builder().unhandled_failures(failures).build();
    bus.subscribe_after_commit("notify", |_: Issued| async { Err(Defect::msg("boom")) })
        .expect("subscribed");
    let envelope = bus.envelop(&[issued("a")]).expect("sealed").remove(0);
    let outcome = bus.deliver(&envelope, |reaction| reaction).await;
    assert!(matches!(outcome, Err(DeliveryFailure::Failed(_))));
    assert_eq!(
        reported.try_recv().map(|f| f.source).ok(),
        Some("notify".to_owned())
    );
}

#[tokio::test]
async fn a_recording_bus_records_what_was_published_and_runs_nothing() {
    let recording = RecordingEventBus::new();
    let bus = recording.bus();
    bus.subscribe(|_: Issued| async { Err(Defect::msg("never runs")) });
    bus.dispatch(vec![issued("a"), logged("b")])
        .await
        .expect("recorded");
    assert_eq!(recording.all().len(), 2);
    assert_eq!(
        recording.of_type::<Issued>(),
        vec![Issued { id: "a".to_owned() }]
    );
}
