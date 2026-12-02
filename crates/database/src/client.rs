use std::future::Future;
#[cfg(not(target_arch = "wasm32"))]
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(not(target_arch = "wasm32"))]
use deadpool_postgres::{Manager, ManagerConfig, RecyclingMethod, Runtime};
#[cfg(not(target_arch = "wasm32"))]
use tokio_postgres::NoTls;
use tokio_postgres::Row;
#[cfg(not(target_arch = "wasm32"))]
use tokio_postgres::config::SslMode;
use tokio_postgres::types::{ToSql, Type};

use crate::config::{Config, PoolSettings, StatementMode};
#[cfg(target_arch = "wasm32")]
use crate::connection::Connect;
use crate::connection::{Pool, Pooled, prepare};
use crate::decode::{FromRow, decode_all, decode_exactly_one, decode_first};
use crate::error::{DatabaseDefect, DatabaseFailure, map_pool_error, map_sql_error};
use crate::params::SqlParam;
use crate::scope::{ConnectionScope, Transaction};

static NEXT_DATABASE_ID: AtomicU64 = AtomicU64::new(1);

/// The pooled client. Every statement joins the ambient transaction of this database when one is
/// open in the current task, and takes a pooled connection otherwise.
#[derive(Clone)]
pub struct Database {
    inner: Arc<Inner>,
}

struct Inner {
    id: u64,
    pool: Pool,
    settings: PoolSettings,
}

#[derive(Clone, Copy)]
enum Statement {
    Query,
    Execute,
    Batch,
}

enum Outcome {
    Rows(Vec<Row>),
    Affected(u64),
    Done,
}

impl Database {
    /// Builds the pool. No connection is opened until the first statement.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn connect(config: &Config) -> Result<Self, DatabaseFailure> {
        let settings = config.pool_settings();
        let mut pg_config = tokio_postgres::Config::from_str(&config.driver_url())
            .map_err(|error| DatabaseDefect::caused_by("the database URL does not parse", error))?;
        pg_config.connect_timeout(settings.connect_timeout);

        let manager_config = ManagerConfig {
            recycling_method: RecyclingMethod::Fast,
        };

        let manager = if settings.verify_certificates {
            pg_config.ssl_mode(SslMode::Require);
            Manager::from_config(pg_config, tls_connector()?, manager_config)
        } else {
            pg_config.ssl_mode(SslMode::Disable);
            Manager::from_config(pg_config, NoTls, manager_config)
        };

        let pool = Pool::builder(manager)
            .max_size(settings.max_connections)
            .runtime(Runtime::Tokio1)
            .wait_timeout(Some(settings.checkout_timeout))
            .create_timeout(Some(settings.connect_timeout))
            .build()
            .map_err(|error| DatabaseDefect::caused_by("the pool does not build", error))?;

        Ok(Self {
            inner: Arc::new(Inner {
                id: NEXT_DATABASE_ID.fetch_add(1, Ordering::Relaxed),
                pool,
                settings,
            }),
        })
    }

    /// A pool over clients the platform connects, at most `max_connections` of them. No
    /// connection is opened until the first statement.
    #[cfg(target_arch = "wasm32")]
    pub fn connect_with(
        config: &Config,
        connect: Arc<dyn Connect>,
    ) -> Result<Self, DatabaseFailure> {
        let settings = config.pool_settings();
        let pool = Pool::builder(crate::connection::Manager { connect })
            .max_size(settings.max_connections)
            .build()
            .map_err(|error| DatabaseDefect::caused_by("the pool does not build", error))?;

        Ok(Self {
            inner: Arc::new(Inner {
                id: NEXT_DATABASE_ID.fetch_add(1, Ordering::Relaxed),
                pool,
                settings,
            }),
        })
    }

    pub fn settings(&self) -> &PoolSettings {
        &self.inner.settings
    }

    /// Every row, each decoded; a row that does not decode is a defect.
    pub async fn rows<R: FromRow>(
        &self,
        sql: &str,
        params: &[&dyn SqlParam],
    ) -> Result<Vec<R>, DatabaseFailure> {
        decode_all(&self.query(sql, params).await?)
    }

    /// The first row decoded, or `None` when the statement matched none.
    pub async fn maybe_row<R: FromRow>(
        &self,
        sql: &str,
        params: &[&dyn SqlParam],
    ) -> Result<Option<R>, DatabaseFailure> {
        decode_first(&self.query(sql, params).await?)
    }

    /// Exactly one row; none is a defect.
    pub async fn row<R: FromRow>(
        &self,
        sql: &str,
        params: &[&dyn SqlParam],
    ) -> Result<R, DatabaseFailure> {
        decode_exactly_one(&self.query(sql, params).await?)
    }

    /// A write; answers the number of rows it affected.
    pub async fn exec(&self, sql: &str, params: &[&dyn SqlParam]) -> Result<u64, DatabaseFailure> {
        match self.run(Statement::Execute, sql, params).await? {
            Outcome::Affected(count) => Ok(count),
            _ => Err(DatabaseFailure::defect("exec produced no row count")),
        }
    }

    /// Several parameterless statements over the simple protocol — DDL, `TRUNCATE`.
    pub async fn batch_execute(&self, sql: &str) -> Result<(), DatabaseFailure> {
        self.run(Statement::Batch, sql, &[]).await.map(|_| ())
    }

    /// Opens a top-level transaction on a connection of its own.
    pub async fn begin(&self) -> Result<Transaction, DatabaseFailure> {
        let connection = self.inner.pool.get().await.map_err(map_pool_error)?;
        let scope = ConnectionScope::new(
            self.inner.id,
            self.inner.settings.statement_mode,
            connection,
        );

        Transaction::begin(scope).await
    }

    /// Whether a transaction of this database is ambient to the current task.
    pub fn in_transaction(&self) -> bool {
        self.ambient_scope().is_some()
    }

    /// Depth-aware: the outermost call opens a transaction and makes it ambient for `body`, a
    /// nested one opens a savepoint on it. `Ok` commits (releases), `Err` rolls back.
    pub async fn with_transaction<T, E, F>(&self, body: F) -> Result<Result<T, E>, DatabaseFailure>
    where
        F: Future<Output = Result<T, E>>,
    {
        if let Some(scope) = self.ambient_scope() {
            let savepoint = scope.savepoint().await?;
            let outcome = body.await;

            match outcome {
                Ok(_) => savepoint.release().await?,
                Err(_) => savepoint.rollback().await?,
            }

            return Ok(outcome);
        }

        let transaction = self.begin().await?;
        let outcome = transaction.run(body).await;

        match outcome {
            Ok(_) => transaction.commit().await?,
            Err(_) => transaction.rollback().await?,
        }

        Ok(outcome)
    }

    pub fn close(&self) {
        self.inner.pool.close();
    }

    fn ambient_scope(&self) -> Option<ConnectionScope> {
        ConnectionScope::current().filter(|scope| scope.belongs_to(self.inner.id))
    }

    async fn query(
        &self,
        sql: &str,
        params: &[&dyn SqlParam],
    ) -> Result<Vec<Row>, DatabaseFailure> {
        match self.run(Statement::Query, sql, params).await? {
            Outcome::Rows(rows) => Ok(rows),
            _ => Err(DatabaseFailure::defect("query produced no rows")),
        }
    }

    async fn run(
        &self,
        statement: Statement,
        sql: &str,
        params: &[&dyn SqlParam],
    ) -> Result<Outcome, DatabaseFailure> {
        if let Some(scope) = self.ambient_scope() {
            let mut state = scope.lock().await?;
            let result = execute(
                state.connection()?,
                scope.statement_mode(),
                statement,
                sql,
                params,
            )
            .await;

            return result.map_err(|error| {
                state.record_failure(&error);
                map_sql_error(error)
            });
        }

        let connection = self.inner.pool.get().await.map_err(map_pool_error)?;

        execute(
            &connection,
            self.inner.settings.statement_mode,
            statement,
            sql,
            params,
        )
        .await
        .map_err(map_sql_error)
    }
}

async fn execute(
    client: &Pooled,
    mode: StatementMode,
    statement: Statement,
    sql: &str,
    params: &[&dyn SqlParam],
) -> Result<Outcome, tokio_postgres::Error> {
    if let Statement::Batch = statement {
        client.batch_execute(sql).await?;
        return Ok(Outcome::Done);
    }

    let execute = matches!(statement, Statement::Execute);

    match mode {
        StatementMode::Cached => {
            let types: Vec<Type> = params.iter().map(|param| param.pg_type()).collect();
            let prepared = prepare(client, sql, &types).await?;
            let values: Vec<&(dyn ToSql + Sync)> = params
                .iter()
                .map(|param| *param as &(dyn ToSql + Sync))
                .collect();

            if execute {
                return client
                    .execute(&prepared, &values)
                    .await
                    .map(Outcome::Affected);
            }
            client.query(&prepared, &values).await.map(Outcome::Rows)
        }
        StatementMode::Unnamed => {
            let typed: Vec<(&(dyn ToSql + Sync), Type)> = params
                .iter()
                .map(|param| (*param as &(dyn ToSql + Sync), param.pg_type()))
                .collect();

            if execute {
                return client
                    .execute_typed(sql, &typed)
                    .await
                    .map(Outcome::Affected);
            }
            client.query_typed(sql, &typed).await.map(Outcome::Rows)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn tls_connector() -> Result<tokio_postgres_rustls::MakeRustlsConnect, DatabaseFailure> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };

    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|error| DatabaseDefect::caused_by("TLS does not configure", error))?
    .with_root_certificates(roots)
    .with_no_client_auth();

    Ok(tokio_postgres_rustls::MakeRustlsConnect::new(config))
}
