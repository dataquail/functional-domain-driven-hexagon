use std::time::Duration;

use pretty_assertions::assert_eq;

use crate::test_fixtures::{Echo, EchoOnly, EchoRejected, Explode, Probe, Slow, test_dispatcher};
use crate::{Failure, HandlerPanicked};

tokio::task_local! {
    static CALLER: &'static str;
}

#[tokio::test]
async fn resolves_with_the_declared_success() {
    let dispatcher = test_dispatcher(&Probe::default());
    let result = dispatcher
        .execute(Echo {
            subject: "hello".to_owned(),
        })
        .await;
    assert_eq!(result.ok(), Some("echo:hello".to_owned()));
}

#[tokio::test]
async fn a_declared_failure_arrives_as_itself() {
    let dispatcher = test_dispatcher(&Probe::default());
    let result = dispatcher
        .execute(Echo {
            subject: "reject".to_owned(),
        })
        .await;
    let failure = result.expect_err("rejected");
    assert_eq!(
        failure.expected(),
        Some(&EchoRejected {
            subject: "reject".to_owned()
        })
    );
}

#[tokio::test]
async fn a_handler_panic_reaches_the_caller_as_a_defect() {
    let dispatcher = test_dispatcher(&Probe::default());
    let failure = dispatcher.execute(Explode).await.expect_err("panicked");
    let defect = failure.as_defect().expect("a defect");
    assert_eq!(
        defect
            .downcast_ref::<HandlerPanicked>()
            .map(|p| p.message.as_str()),
        Some("handler exploded")
    );
}

#[tokio::test]
async fn a_handler_panic_leaves_concurrent_dispatches_alone() {
    let probe = Probe::default();
    let dispatcher = test_dispatcher(&probe);
    let bystander = tokio::spawn(dispatcher.execute(Slow { millis: 50 }));
    probe.started.notified().await;
    let exploded = dispatcher.execute(Explode).await;
    assert!(matches!(exploded, Err(Failure::Defect(_))));
    let survived = bystander.await.expect("bystander task");
    assert!(survived.is_ok());
    assert!(!probe.was_dropped());
}

#[tokio::test]
async fn dropping_the_dispatch_cancels_the_handler() {
    let probe = Probe::default();
    let dispatcher = test_dispatcher(&probe);
    let timed_out = tokio::time::timeout(
        Duration::from_millis(10),
        dispatcher.execute(Slow { millis: 5_000 }),
    )
    .await;
    assert!(timed_out.is_err());
    assert!(probe.was_dropped());
}

#[tokio::test]
async fn a_handler_runs_in_the_dispatching_task_and_sees_its_task_locals() {
    let dispatcher = std::sync::Arc::new(crate::Dispatcher::new(
        crate::handlers_of(crate::test_fixtures::TestCommandHandlers {
            echo: crate::handler(|_: Echo| async {
                Ok(CALLER
                    .try_with(|caller| (*caller).to_owned())
                    .unwrap_or_default())
            }),
            ..crate::test_fixtures::test_handlers(&Probe::default())
        }),
        crate::DispatcherOptions::new(),
    ));
    let seen = CALLER
        .scope(
            "request-1",
            dispatcher.execute(Echo {
                subject: String::new(),
            }),
        )
        .await;
    assert_eq!(seen.ok(), Some("request-1".to_owned()));
}

#[tokio::test]
async fn concurrent_dispatches_all_resolve_independently() {
    let dispatcher = test_dispatcher(&Probe::default());
    let results = futures::future::join_all(["a", "reject", "c"].map(|subject| {
        dispatcher.execute(Echo {
            subject: subject.to_owned(),
        })
    }))
    .await;
    let summary: Vec<_> = results.iter().map(Result::is_ok).collect();
    assert_eq!(summary, vec![true, false, true]);
}

#[tokio::test]
async fn a_subset_dispatches_through_handlers_registered_by_the_whole_group() {
    let dispatcher = test_dispatcher(&Probe::default());
    let granted = dispatcher.subset::<EchoOnly>();
    assert_eq!(granted.tags(), &["Echo"]);
    let result = granted
        .execute(Echo {
            subject: "peer".to_owned(),
        })
        .await;
    assert_eq!(result.ok(), Some("echo:peer".to_owned()));
}
