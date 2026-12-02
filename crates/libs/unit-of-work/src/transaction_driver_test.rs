use async_trait::async_trait;
use futures::future::BoxFuture;
use pretty_assertions::assert_eq;

use crate::{DriverError, RunError, TransactionDriver, TransactionFailed, UnitOfWork};

tokio::task_local! {
    static HOST_AMBIENT: u64;
}

fn host_ambient() -> Option<u64> {
    HOST_AMBIENT.try_with(|scope| *scope).ok()
}

struct AmbientDriver;

#[async_trait]
impl TransactionDriver for AmbientDriver {
    type Handle = u64;

    fn enter<'a>(&'a self, handle: &u64, body: BoxFuture<'a, ()>) -> BoxFuture<'a, ()> {
        Box::pin(HOST_AMBIENT.scope(*handle, body))
    }

    async fn begin(&self) -> Result<u64, DriverError> {
        Ok(42)
    }

    async fn commit(&self, _: u64) -> Result<(), DriverError> {
        Ok(())
    }

    async fn rollback(&self, _: u64) -> Result<(), DriverError> {
        Ok(())
    }

    async fn savepoint(&self, _: &u64, _: usize) -> Result<(), DriverError> {
        Ok(())
    }

    async fn release_savepoint(&self, _: &u64, _: usize) -> Result<(), DriverError> {
        Ok(())
    }

    async fn rollback_to_savepoint(&self, _: &u64, _: usize) -> Result<(), DriverError> {
        Ok(())
    }
}

struct ForgetfulDriver;

#[async_trait]
impl TransactionDriver for ForgetfulDriver {
    type Handle = ();

    fn enter<'a>(&'a self, _: &(), body: BoxFuture<'a, ()>) -> BoxFuture<'a, ()> {
        drop(body);
        Box::pin(async {})
    }

    async fn begin(&self) -> Result<(), DriverError> {
        Ok(())
    }

    async fn commit(&self, _: ()) -> Result<(), DriverError> {
        Ok(())
    }

    async fn rollback(&self, _: ()) -> Result<(), DriverError> {
        Ok(())
    }

    async fn savepoint(&self, _: &(), _: usize) -> Result<(), DriverError> {
        Ok(())
    }

    async fn release_savepoint(&self, _: &(), _: usize) -> Result<(), DriverError> {
        Ok(())
    }

    async fn rollback_to_savepoint(&self, _: &(), _: usize) -> Result<(), DriverError> {
        Ok(())
    }
}

#[tokio::test]
async fn the_body_and_every_nested_scope_run_inside_the_drivers_ambient() {
    let uow = UnitOfWork::new(AmbientDriver);
    let nested = uow.clone();
    let seen: Result<_, RunError<()>> = uow
        .run(async move {
            let outer = host_ambient();
            let inner = nested
                .run(async { Ok::<_, ()>(host_ambient()) })
                .await
                .map_err(|_| ())?;
            Ok((outer, inner))
        })
        .await;
    assert_eq!(seen, Ok((Some(42), Some(42))));
    assert_eq!(host_ambient(), None);
}

#[tokio::test]
async fn a_driver_that_never_runs_the_body_fails_the_boundary() {
    let uow = UnitOfWork::new(ForgetfulDriver);
    let result: Result<(), RunError<()>> = uow.run(async { Ok(()) }).await;
    assert_eq!(
        result,
        Err(RunError::TransactionFailed(TransactionFailed::new(
            "the transaction driver did not run the unit of work"
        )))
    );
}
