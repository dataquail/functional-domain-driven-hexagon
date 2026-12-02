use std::time::Duration;

use pretty_assertions::assert_eq;
use tokio::sync::mpsc;

use crate::test_fixtures::{Issued, Logged, issued, logged};
use crate::{Event, EventBus, Saga, SagaRunner, UnhandledFailureKind, make_unhandled_failures};

async fn within<T>(future: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(2), future)
        .await
        .expect("in time")
}

#[tokio::test]
async fn correlates_two_events_before_acting() {
    let bus = EventBus::new();
    let (decided, mut decisions) = mpsc::unbounded_channel();
    let saga = Saga::new(
        "Correlator",
        &[Issued::TAG, Logged::TAG],
        move |mut events| async move {
            let (mut saw_issued, mut saw_logged) = (false, false);
            while let Some(event) = events.next().await {
                saw_issued |= event.is::<Issued>();
                saw_logged |= event.is::<Logged>();
                if saw_issued && saw_logged {
                    let _ = decided.send("both");
                    return;
                }
            }
        },
    );
    let _runner = SagaRunner::start(&bus, vec![saga]);
    bus.dispatch(vec![issued("a")]).await.expect("dispatched");
    assert!(decisions.try_recv().is_err());
    bus.dispatch(vec![logged("b")]).await.expect("dispatched");
    assert_eq!(within(decisions.recv()).await, Some("both"));
}

#[tokio::test]
async fn each_saga_receives_only_the_events_it_declared() {
    let bus = EventBus::new();
    let (seen, mut tags) = mpsc::unbounded_channel();
    let saga = Saga::new("LoggedOnly", &[Logged::TAG], move |mut events| async move {
        while let Some(event) = events.next().await {
            let _ = seen.send(event.tag());
        }
    });
    let _runner = SagaRunner::start(&bus, vec![saga]);
    bus.dispatch(vec![issued("a"), logged("b")])
        .await
        .expect("dispatched");
    assert_eq!(within(tags.recv()).await, Some("Logged"));
    assert!(tags.try_recv().is_err());
}

#[tokio::test]
async fn a_saga_that_dies_is_reported_and_leaves_the_others_running() {
    let failures = make_unhandled_failures();
    let mut reported = failures.subscribe();
    let bus = EventBus::builder().unhandled_failures(failures).build();
    let (seen, mut survivor) = mpsc::unbounded_channel();
    let dies = Saga::new("Dies", &[Issued::TAG], |mut events| async move {
        if events.next().await.is_some() {
            panic!("saga exploded");
        }
    });
    let lives = Saga::new("Lives", &[Issued::TAG], move |mut events| async move {
        while let Some(event) = events.next().await {
            let _ = seen.send(event.downcast_ref::<Issued>().map(|e| e.id.clone()));
        }
    });
    let _runner = SagaRunner::start(&bus, vec![dies, lives]);
    bus.dispatch(vec![issued("a")]).await.expect("dispatched");
    let failure = within(reported.recv()).await.expect("reported");
    assert_eq!(
        (failure.source.as_str(), failure.kind),
        ("Dies", UnhandledFailureKind::Saga)
    );
    bus.dispatch(vec![issued("b")]).await.expect("dispatched");
    assert_eq!(within(survivor.recv()).await, Some(Some("a".to_owned())));
    assert_eq!(within(survivor.recv()).await, Some(Some("b".to_owned())));
}

#[tokio::test]
async fn a_slow_saga_does_not_hold_up_the_dispatch() {
    let bus = EventBus::new();
    let saga = Saga::new("Slow", &[Issued::TAG], |mut events| async move {
        while events.next().await.is_some() {
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
    let _runner = SagaRunner::start(&bus, vec![saga]);
    within(bus.dispatch(vec![issued("a"), issued("b")]))
        .await
        .expect("dispatched");
}

#[tokio::test]
async fn shutting_down_is_not_reported_as_a_failure() {
    let failures = make_unhandled_failures();
    let mut reported = failures.subscribe();
    let bus = EventBus::builder().unhandled_failures(failures).build();
    let saga = Saga::new("Waits", &[Issued::TAG], |mut events| async move {
        while events.next().await.is_some() {}
    });
    let runner = SagaRunner::start(&bus, vec![saga]);
    tokio::task::yield_now().await;
    runner.shutdown();
    tokio::task::yield_now().await;
    assert!(reported.try_recv().is_err());
}
