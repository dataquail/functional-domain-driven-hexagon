//! Where a statement's connection comes from: deadpool over tokio's sockets in a process, and in
//! a Worker a pool over clients the platform connects (a `worker::Socket` to Hyperdrive).

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::*;
#[cfg(target_arch = "wasm32")]
pub(crate) use worker::*;
#[cfg(target_arch = "wasm32")]
pub use worker::{Connect, ConnectError, ConnectFuture};

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use tokio_postgres::Statement;
    use tokio_postgres::types::Type;

    pub(crate) type Pool = deadpool_postgres::Pool;
    pub(crate) type Pooled = deadpool_postgres::Object;
    pub(crate) type PoolError = deadpool_postgres::PoolError;

    pub(crate) fn map_backend_error(error: tokio_postgres::Error) -> crate::DatabaseFailure {
        crate::error::map_sql_error(error)
    }

    pub(crate) async fn prepare(
        client: &Pooled,
        sql: &str,
        types: &[Type],
    ) -> Result<Statement, tokio_postgres::Error> {
        client.prepare_typed_cached(sql, types).await
    }

    /// Closes the connection instead of returning it to the pool.
    pub(crate) fn discard(connection: Pooled) {
        drop(deadpool_postgres::Object::take(connection));
    }
}

#[cfg(target_arch = "wasm32")]
mod worker {
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::Arc;

    use deadpool::managed::{self, Metrics, RecycleError, RecycleResult};
    use tokio_postgres::types::Type;
    use tokio_postgres::{Client, Statement};

    use crate::error::{DatabaseFailure, DatabaseUnavailable, map_sql_error};

    /// Why a connection could not be opened: the socket itself, or the Postgres handshake.
    #[derive(Debug, thiserror::Error)]
    pub enum ConnectError {
        #[error("the socket did not open: {0}")]
        Socket(String),
        #[error(transparent)]
        Postgres(#[from] tokio_postgres::Error),
    }

    pub type ConnectFuture = Pin<Box<dyn Future<Output = Result<Client, ConnectError>> + Send>>;

    /// Opens one connection for the invocation; the platform drives its `Connection` itself.
    pub trait Connect: Send + Sync + 'static {
        fn connect(&self) -> ConnectFuture;
    }

    pub(crate) struct Manager {
        pub(crate) connect: Arc<dyn Connect>,
    }

    impl managed::Manager for Manager {
        type Type = Client;
        type Error = ConnectError;

        async fn create(&self) -> Result<Client, ConnectError> {
            self.connect.connect().await
        }

        async fn recycle(&self, client: &mut Client, _: &Metrics) -> RecycleResult<Self::Error> {
            if client.is_closed() {
                return Err(RecycleError::message("the connection is closed"));
            }
            Ok(())
        }
    }

    pub(crate) type Pool = managed::Pool<Manager>;
    pub(crate) type Pooled = managed::Object<Manager>;
    pub(crate) type PoolError = managed::PoolError<ConnectError>;

    pub(crate) fn map_backend_error(error: ConnectError) -> DatabaseFailure {
        match error {
            ConnectError::Postgres(error) => map_sql_error(error),
            ConnectError::Socket(message) => {
                DatabaseFailure::Unavailable(DatabaseUnavailable::new(message))
            }
        }
    }

    pub(crate) async fn prepare(
        client: &Pooled,
        sql: &str,
        types: &[Type],
    ) -> Result<Statement, tokio_postgres::Error> {
        client.prepare_typed(sql, types).await
    }

    pub(crate) fn discard(connection: Pooled) {
        drop(managed::Object::take(connection));
    }
}
