use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::future::BoxFuture;
use pretty_assertions::assert_eq;
use tracing::Instrument;

use crate::test_fixtures::{
    Echo, EchoRejected, Probe, Slow, TestCommands, attribute, capture_spans, test_handlers,
};
use crate::testing::InMemoryMetrics;
use crate::{
    DeadlineExceeded, Defect, DispatchContext, Dispatcher, DispatcherOptions, Middleware, Next,
    Outcome, OutcomeKind, SideKind, SpanAttributes, deadline, handlers_of, metrics,
};

struct Recording {
    name: &'static str,
    log: Arc<Mutex<Vec<String>>>,
}

impl Middleware for Recording {
    fn handle<'a>(
        &'a self,
        context: &'a DispatchContext,
        next: Next<'a>,
    ) -> BoxFuture<'a, Outcome> {
        Box::pin(async move {
            self.log.lock().expect("log").push(format!(
                "{}:before:{}:{}",
                self.name, context.side, context.tag
            ));
            let outcome = next.run().await;
            self.log
                .lock()
                .expect("log")
                .push(format!("{}:after:{:?}", self.name, outcome.kind()));
            outcome
        })
    }
}

struct Veto;

impl Middleware for Veto {
    fn handle<'a>(&'a self, _: &'a DispatchContext, _: Next<'a>) -> BoxFuture<'a, Outcome> {
        Box::pin(async { Outcome::defect(Defect::msg("vetoed")) })
    }
}

fn dispatcher_with(
    options: DispatcherOptions<TestCommands>,
    probe: &Probe,
) -> Dispatcher<TestCommands> {
    Dispatcher::new(handlers_of(test_handlers(probe)), options)
}

fn echo(subject: &str) -> Echo {
    Echo {
        subject: subject.to_owned(),
    }
}

#[tokio::test]
async fn wraps_a_dispatch_outermost_first_seeing_tag_and_side() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let options = DispatcherOptions::new()
        .middleware(Arc::new(Recording {
            name: "outer",
            log: Arc::clone(&log),
        }))
        .middleware(Arc::new(Recording {
            name: "inner",
            log: Arc::clone(&log),
        }));
    let result = dispatcher_with(options, &Probe::default())
        .execute(echo("a"))
        .await;
    assert!(result.is_ok());
    assert_eq!(
        *log.lock().expect("log"),
        vec![
            "outer:before:command:Echo",
            "inner:before:command:Echo",
            "inner:after:Success",
            "outer:after:Success",
        ]
    );
}

#[tokio::test]
async fn a_declared_failure_still_arrives_as_itself_through_middleware() {
    let options = DispatcherOptions::new().middleware(Arc::new(Recording {
        name: "only",
        log: Arc::default(),
    }));
    let failure = dispatcher_with(options, &Probe::default())
        .execute(echo("reject"))
        .await
        .expect_err("rejected");
    assert_eq!(
        failure.expected(),
        Some(&EchoRejected {
            subject: "reject".to_owned()
        })
    );
}

#[tokio::test]
async fn a_middleware_can_only_add_a_defect_never_a_value() {
    let options = DispatcherOptions::new().middleware(Arc::new(Veto));
    let failure = dispatcher_with(options, &Probe::default())
        .execute(echo("a"))
        .await
        .expect_err("vetoed");
    assert_eq!(
        failure.as_defect().map(ToString::to_string),
        Some("vetoed".to_owned())
    );
}

#[tokio::test]
async fn metrics_count_a_success_and_a_failure_separately_and_time_both() {
    let recorder = Arc::new(InMemoryMetrics::new());
    let options = DispatcherOptions::new().middleware(metrics(recorder.clone()));
    let dispatcher = dispatcher_with(options, &Probe::default());
    let _ = dispatcher.execute(echo("a")).await;
    let _ = dispatcher.execute(echo("reject")).await;
    let measured: Vec<_> = recorder
        .measurements()
        .into_iter()
        .map(|m| (m.tag, m.side, m.outcome))
        .collect();
    assert_eq!(
        measured,
        vec![
            ("Echo", SideKind::Command, OutcomeKind::Success),
            ("Echo", SideKind::Command, OutcomeKind::Failure),
        ]
    );
}

#[tokio::test]
async fn a_deadline_passes_a_dispatch_that_finishes_in_time_straight_through() {
    let options = DispatcherOptions::new().middleware(deadline(Duration::from_secs(5)));
    let dispatcher = dispatcher_with(options, &Probe::default());
    assert_eq!(
        dispatcher.execute(echo("a")).await.ok(),
        Some("echo:a".to_owned())
    );
    assert!(
        dispatcher
            .execute(echo("reject"))
            .await
            .err()
            .and_then(|f| f.expected().cloned())
            .is_some()
    );
}

#[tokio::test]
async fn a_deadline_raises_expiry_as_a_defect_and_aborts_the_handler() {
    let probe = Probe::default();
    let options = DispatcherOptions::new().middleware(deadline(Duration::from_millis(20)));
    let failure = dispatcher_with(options, &probe)
        .execute(Slow { millis: 5_000 })
        .await
        .expect_err("expired");
    let exceeded = failure
        .as_defect()
        .and_then(|defect| defect.downcast_ref::<DeadlineExceeded>().cloned());
    assert_eq!(
        exceeded,
        Some(DeadlineExceeded {
            tag: "Slow".to_owned(),
            side: "command".to_owned(),
            after: "20ms".to_owned(),
        })
    );
    assert!(probe.was_dropped());
}

#[tokio::test]
async fn the_default_span_is_named_for_the_tag_nested_under_the_caller_with_extracted_attributes() {
    let capture = capture_spans();
    let options = DispatcherOptions::new().span_attributes(
        SpanAttributes::<TestCommands>::new()
            .with(|echo: &Echo| vec![("echo.subject", echo.subject.clone().into())]),
    );
    let dispatcher = dispatcher_with(options, &Probe::default());
    let _ = dispatcher
        .execute(echo("traced"))
        .instrument(tracing::info_span!("caller"))
        .await;

    let caller = capture.named("caller");
    let dispatch = capture.named("command.Echo");
    assert_eq!(dispatch.parent_span_id, caller.span_context.span_id());
    assert_eq!(attribute(&dispatch, "command.tag"), Some("Echo".to_owned()));
    assert_eq!(
        attribute(&dispatch, "echo.subject"),
        Some("traced".to_owned())
    );
}
