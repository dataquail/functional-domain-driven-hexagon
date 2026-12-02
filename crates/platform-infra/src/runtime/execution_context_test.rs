use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use pretty_assertions::assert_eq;

use crate::runtime::ExecutionContext;

#[tokio::test]
async fn runs_the_work_without_the_caller_awaiting_it() {
    let context = ExecutionContext::new();
    let (sender, receiver) = tokio::sync::oneshot::channel();
    context.wait_until(async move {
        let _ = sender.send("touched");
    });
    assert_eq!(receiver.await.unwrap(), "touched");
}

#[tokio::test]
async fn drain_waits_for_every_task_including_those_a_task_scheduled() {
    let context = ExecutionContext::new();
    let done = Arc::new(AtomicUsize::new(0));
    let (inner_context, inner_done) = (context.clone(), Arc::clone(&done));
    context.wait_until(async move {
        tokio::task::yield_now().await;
        inner_done.fetch_add(1, Ordering::SeqCst);
        let nested = Arc::clone(&inner_done);
        inner_context.wait_until(async move {
            tokio::task::yield_now().await;
            nested.fetch_add(1, Ordering::SeqCst);
        });
    });
    context.drain().await;
    assert_eq!(done.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_panicking_task_does_not_stop_drain() {
    let context = ExecutionContext::new();
    context.wait_until(async { panic!("touch failed") });
    context.drain().await;
}
