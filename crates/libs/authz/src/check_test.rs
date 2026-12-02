use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use pretty_assertions::assert_eq;

use crate::test_fixtures::{ALICE, App, Caller, Unavailable, always, failing};
use crate::{BoxCheck, all_of, any_of, check_fn};

fn counting(answer: bool, calls: &Arc<AtomicUsize>) -> BoxCheck<App, ()> {
    let calls = Arc::clone(calls);
    check_fn(move |_: &Caller, (): &()| {
        calls.fetch_add(1, Ordering::SeqCst);
        Box::pin(async move { Ok(answer) })
    })
}

async fn run(check: BoxCheck<App, ()>) -> Result<bool, Unavailable> {
    check.check(&ALICE, &()).await
}

#[tokio::test]
async fn any_of_returns_true_at_the_first_passing_check_without_running_the_rest() {
    let calls = Arc::new(AtomicUsize::new(0));
    let result = run(any_of(vec![always(true), counting(true, &calls)])).await;
    assert_eq!(result, Ok(true));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn any_of_returns_true_when_a_later_check_passes() {
    assert_eq!(
        run(any_of(vec![always(false), always(true)])).await,
        Ok(true)
    );
}

#[tokio::test]
async fn any_of_returns_false_when_every_check_does_and_when_there_are_none() {
    assert_eq!(
        run(any_of(vec![always(false), always(false)])).await,
        Ok(false)
    );
    assert_eq!(run(any_of(vec![])).await, Ok(false));
}

#[tokio::test]
async fn all_of_returns_true_only_when_every_check_passes_and_vacuously_with_none() {
    assert_eq!(
        run(all_of(vec![always(true), always(true)])).await,
        Ok(true)
    );
    assert_eq!(run(all_of(vec![])).await, Ok(true));
}

#[tokio::test]
async fn all_of_returns_false_at_the_first_failing_check_without_running_the_rest() {
    let calls = Arc::new(AtomicUsize::new(0));
    let result = run(all_of(vec![always(false), counting(true, &calls)])).await;
    assert_eq!(result, Ok(false));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_check_failure_propagates_through_the_combinators() {
    assert_eq!(
        run(any_of(vec![failing(), always(true)])).await,
        Err(Unavailable)
    );
    assert_eq!(
        run(all_of(vec![always(true), failing()])).await,
        Err(Unavailable)
    );
}
