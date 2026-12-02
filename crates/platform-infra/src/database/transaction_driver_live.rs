use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use database::{ConnectionScope, Database, DatabaseFailure, Savepoint, Transaction};
use futures::future::BoxFuture;
use unit_of_work::{DriverError, PersistenceUnavailable, TransactionDriver, TransactionFailed};

/// One unit of work's open transaction and its savepoint stack.
pub struct PgScope {
    scope: ConnectionScope,
    transaction: Mutex<Option<Transaction>>,
    savepoints: Mutex<Vec<Savepoint>>,
}

impl PgScope {
    pub fn connection_scope(&self) -> ConnectionScope {
        self.scope.clone()
    }

    fn take_transaction(&self) -> Result<Transaction, DriverError> {
        self.transaction
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .ok_or_else(|| TransactionFailed::new("the transaction is already finished").into())
    }

    fn pop_savepoint(&self, depth: usize) -> Result<Savepoint, DriverError> {
        let mut savepoints = self
            .savepoints
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match savepoints.last() {
            Some(innermost) if usize::try_from(innermost.depth()).ok() == Some(depth) => {
                savepoints.pop().ok_or_else(|| out_of_order(depth))
            }
            _ => Err(out_of_order(depth)),
        }
    }
}

fn out_of_order(depth: usize) -> DriverError {
    TransactionFailed::new(format!("savepoint {depth} is not the innermost one")).into()
}

fn driver_error(failure: DatabaseFailure) -> DriverError {
    match failure {
        DatabaseFailure::Unavailable(unavailable) => {
            PersistenceUnavailable::new(unavailable.message).into()
        }
        DatabaseFailure::Error(error) => TransactionFailed::new(error.message).into(),
        DatabaseFailure::Defect(defect) => TransactionFailed::new(defect.to_string()).into(),
    }
}

/// The SQL binding for the unit of work: the only piece that knows it is a Postgres
/// transaction. `enter` makes the transaction's connection ambient, so every statement of every
/// `Database` clone of this pool inside the unit of work joins it.
#[derive(Clone)]
pub struct TransactionDriverLive {
    database: Database,
}

impl TransactionDriverLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl TransactionDriver for TransactionDriverLive {
    type Handle = Arc<PgScope>;

    fn enter<'a>(&'a self, handle: &Arc<PgScope>, body: BoxFuture<'a, ()>) -> BoxFuture<'a, ()> {
        Box::pin(handle.connection_scope().run(body))
    }

    async fn begin(&self) -> Result<Arc<PgScope>, DriverError> {
        let transaction = self.database.begin().await.map_err(driver_error)?;
        Ok(Arc::new(PgScope {
            scope: transaction.scope(),
            transaction: Mutex::new(Some(transaction)),
            savepoints: Mutex::new(Vec::new()),
        }))
    }

    async fn commit(&self, handle: Arc<PgScope>) -> Result<(), DriverError> {
        handle
            .take_transaction()?
            .commit()
            .await
            .map_err(driver_error)
    }

    async fn rollback(&self, handle: Arc<PgScope>) -> Result<(), DriverError> {
        handle
            .take_transaction()?
            .rollback()
            .await
            .map_err(driver_error)
    }

    async fn savepoint(&self, handle: &Arc<PgScope>, depth: usize) -> Result<(), DriverError> {
        let savepoint = handle.scope.savepoint().await.map_err(driver_error)?;
        if usize::try_from(savepoint.depth()).ok() != Some(depth) {
            savepoint.rollback().await.map_err(driver_error)?;
            return Err(out_of_order(depth));
        }
        handle
            .savepoints
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(savepoint);
        Ok(())
    }

    async fn release_savepoint(
        &self,
        handle: &Arc<PgScope>,
        depth: usize,
    ) -> Result<(), DriverError> {
        handle
            .pop_savepoint(depth)?
            .release()
            .await
            .map_err(driver_error)
    }

    async fn rollback_to_savepoint(
        &self,
        handle: &Arc<PgScope>,
        depth: usize,
    ) -> Result<(), DriverError> {
        handle
            .pop_savepoint(depth)?
            .rollback()
            .await
            .map_err(driver_error)
    }
}
