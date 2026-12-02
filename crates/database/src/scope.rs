use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use deadpool_postgres::Object;
use tokio::sync::{Mutex, MutexGuard};

use crate::config::StatementMode;
use crate::error::{DatabaseFailure, map_sql_error};

tokio::task_local! {
    static AMBIENT: ConnectionScope;
}

const ABORTED_COMMIT: &str = "COMMIT rolled back an aborted transaction";
const FINISHED: &str = "the transaction has already been committed or rolled back";
const ABANDONED_SAVEPOINT: &str = "a savepoint was dropped without release or rollback";
const OPEN_SAVEPOINTS: &str = "the transaction still has open savepoints";
const OUT_OF_ORDER: &str = "a savepoint must be released or rolled back innermost first";

/// One transaction's connection, shared by every statement run inside it. Statements consult
/// [`ConnectionScope::current`] before every call and run on this connection when the scope
/// belongs to their [`crate::Database`], falling back to the pool otherwise.
#[derive(Clone)]
pub struct ConnectionScope {
    inner: Arc<ScopeInner>,
}

struct ScopeInner {
    database_id: u64,
    statement_mode: StatementMode,
    state: Mutex<ScopeState>,
    abandoned_savepoint: AtomicBool,
}

pub(crate) struct ScopeState {
    connection: Option<Object>,
    savepoint_depth: u32,
    aborted: bool,
}

impl ScopeState {
    pub(crate) fn connection(&self) -> Result<&Object, DatabaseFailure> {
        self.connection
            .as_ref()
            .ok_or_else(|| DatabaseFailure::defect(FINISHED))
    }

    pub(crate) fn record_failure(&mut self, error: &tokio_postgres::Error) {
        if error.code().is_some() {
            self.aborted = true;
        }
    }
}

// Dropped mid-transaction (a panic, a cancelled future): closing the socket is what rolls it back.
impl Drop for ScopeInner {
    fn drop(&mut self) {
        if let Some(connection) = self.state.get_mut().connection.take() {
            drop(Object::take(connection));
        }
    }
}

impl ConnectionScope {
    pub(crate) fn new(database_id: u64, statement_mode: StatementMode, connection: Object) -> Self {
        Self {
            inner: Arc::new(ScopeInner {
                database_id,
                statement_mode,
                state: Mutex::new(ScopeState {
                    connection: Some(connection),
                    savepoint_depth: 0,
                    aborted: false,
                }),
                abandoned_savepoint: AtomicBool::new(false),
            }),
        }
    }

    /// The scope ambient to the current task, if any. A spawned task does not inherit it.
    pub fn current() -> Option<Self> {
        AMBIENT.try_with(Clone::clone).ok()
    }

    /// Runs `future` with this scope ambient, so every statement inside joins the transaction.
    pub async fn run<F: Future>(self, future: F) -> F::Output {
        AMBIENT.scope(self, future).await
    }

    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    pub(crate) fn belongs_to(&self, database_id: u64) -> bool {
        self.inner.database_id == database_id
    }

    pub(crate) fn statement_mode(&self) -> StatementMode {
        self.inner.statement_mode
    }

    pub(crate) async fn lock(&self) -> Result<MutexGuard<'_, ScopeState>, DatabaseFailure> {
        if self.inner.abandoned_savepoint.load(Ordering::SeqCst) {
            return Err(DatabaseFailure::defect(ABANDONED_SAVEPOINT));
        }

        Ok(self.inner.state.lock().await)
    }

    /// Opens a savepoint on this scope's transaction; it must be released or rolled back.
    pub async fn savepoint(&self) -> Result<Savepoint, DatabaseFailure> {
        let mut state = self.lock().await?;
        let depth = state.savepoint_depth + 1;
        let name = savepoint_name(depth);

        let result = state
            .connection()?
            .batch_execute(&format!("SAVEPOINT {name}"))
            .await;

        if let Err(error) = result {
            state.record_failure(&error);
            return Err(map_sql_error(error));
        }

        state.savepoint_depth = depth;
        drop(state);

        Ok(Savepoint {
            scope: self.clone(),
            depth,
            finished: false,
        })
    }

    async fn finish(&self, commit: bool) -> Result<(), DatabaseFailure> {
        let abandoned = self.inner.abandoned_savepoint.load(Ordering::SeqCst);
        let mut state = self.inner.state.lock().await;
        let connection = state.connection()?;

        let refusal = if abandoned {
            Some(ABANDONED_SAVEPOINT)
        } else if state.savepoint_depth > 0 {
            Some(OPEN_SAVEPOINTS)
        } else if state.aborted {
            Some(ABORTED_COMMIT)
        } else {
            None
        };

        let statement = if commit && refusal.is_none() {
            "COMMIT"
        } else {
            "ROLLBACK"
        };

        let outcome = connection.batch_execute(statement).await;

        match outcome {
            Ok(()) => {
                state.connection = None;
            }
            Err(error) => {
                if let Some(connection) = state.connection.take() {
                    drop(Object::take(connection));
                }
                return Err(map_sql_error(error));
            }
        }

        match refusal {
            Some(reason) if commit || abandoned => Err(DatabaseFailure::defect(reason)),
            _ => Ok(()),
        }
    }
}

/// An open top-level transaction, owning its connection until commit or rollback.
/// Dropping it unfinished closes the connection, which rolls the transaction back.
pub struct Transaction {
    scope: ConnectionScope,
}

impl Transaction {
    pub(crate) async fn begin(scope: ConnectionScope) -> Result<Self, DatabaseFailure> {
        {
            let mut state = scope.lock().await?;
            if let Err(error) = state.connection()?.batch_execute("BEGIN").await {
                state.record_failure(&error);
                return Err(map_sql_error(error));
            }
        }

        Ok(Self { scope })
    }

    pub fn scope(&self) -> ConnectionScope {
        self.scope.clone()
    }

    /// Runs `future` with this transaction ambient.
    pub async fn run<F: Future>(&self, future: F) -> F::Output {
        self.scope.clone().run(future).await
    }

    pub async fn savepoint(&self) -> Result<Savepoint, DatabaseFailure> {
        self.scope.savepoint().await
    }

    /// Commits, unless a statement failed and was not rolled back to a savepoint: Postgres would
    /// answer `COMMIT` with a silent rollback, so that is a defect here.
    pub async fn commit(self) -> Result<(), DatabaseFailure> {
        self.scope.finish(true).await
    }

    pub async fn rollback(self) -> Result<(), DatabaseFailure> {
        self.scope.finish(false).await
    }
}

/// A savepoint inside a transaction. Dropping it unfinished breaks the transaction: every later
/// statement on it and its commit fail as defects.
pub struct Savepoint {
    scope: ConnectionScope,
    depth: u32,
    finished: bool,
}

impl Savepoint {
    pub fn depth(&self) -> u32 {
        self.depth
    }

    pub async fn release(mut self) -> Result<(), DatabaseFailure> {
        let name = savepoint_name(self.depth);
        self.close(&format!("RELEASE SAVEPOINT {name}"), false)
            .await
    }

    pub async fn rollback(mut self) -> Result<(), DatabaseFailure> {
        let name = savepoint_name(self.depth);
        self.close(
            &format!("ROLLBACK TO SAVEPOINT {name}; RELEASE SAVEPOINT {name}"),
            true,
        )
        .await
    }

    async fn close(&mut self, statement: &str, recovers: bool) -> Result<(), DatabaseFailure> {
        let mut state = self.scope.lock().await?;

        if state.savepoint_depth != self.depth {
            return Err(DatabaseFailure::defect(OUT_OF_ORDER));
        }

        let result = state.connection()?.batch_execute(statement).await;

        if let Err(error) = result {
            state.record_failure(&error);
            return Err(map_sql_error(error));
        }

        state.savepoint_depth -= 1;
        if recovers {
            state.aborted = false;
        }
        self.finished = true;

        Ok(())
    }
}

impl Drop for Savepoint {
    fn drop(&mut self) {
        if !self.finished {
            self.scope
                .inner
                .abandoned_savepoint
                .store(true, Ordering::SeqCst);
        }
    }
}

fn savepoint_name(depth: u32) -> String {
    format!("database_savepoint_{depth}")
}
