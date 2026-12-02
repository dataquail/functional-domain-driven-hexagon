//! The integration-test database: a hard failure when it is missing, unreachable or not a test
//! database, never a skip.

use tokio::sync::OnceCell;

use crate::client::Database;
use crate::config::Config;
use crate::identifier::identifier;
use crate::migrator::reset_and_migrate;

pub const TEST_DATABASE_URL_VARIABLE: &str = "DATABASE_URL_TEST";

static MIGRATED: OnceCell<()> = OnceCell::const_new();

/// `DATABASE_URL_TEST`, refused unless the database it names contains `test`.
#[expect(
    clippy::panic,
    reason = "a misconfigured test database fails the whole run"
)]
pub fn test_database_config() -> Config {
    let Ok(url) = std::env::var(TEST_DATABASE_URL_VARIABLE) else {
        panic!("{TEST_DATABASE_URL_VARIABLE} must be set to run the integration suite");
    };

    let config = Config::new(url).ssl(false);
    let name = config.database_name().unwrap_or_default();

    if !name.to_lowercase().contains("test") {
        panic!(
            "refusing to operate on '{name}' — {TEST_DATABASE_URL_VARIABLE} name must contain 'test'"
        );
    }

    config
}

/// The test database, migrated from scratch once per process.
pub async fn test_database() -> Database {
    connect_migrated(test_database_config()).await
}

/// The client configured as the Worker runs it behind Hyperdrive.
pub async fn test_pooled_database() -> Database {
    connect_migrated(test_database_config().behind_transaction_pooler(true)).await
}

/// Drops every module schema and replays the migrations, once per process.
#[expect(
    clippy::panic,
    reason = "an unmigratable test database fails the whole run"
)]
pub async fn migrate_test_database() {
    MIGRATED
        .get_or_init(|| async {
            let database = connect(test_database_config());
            if let Err(error) = reset_and_migrate(&database).await {
                panic!("the test database does not migrate: {error}");
            }
            database.close();
        })
        .await;
}

/// Empties each schema-qualified table (`"schema.table"`), cascading.
#[expect(
    clippy::panic,
    reason = "a truncate that cannot run is a broken test, not a result"
)]
pub async fn truncate(database: &Database, tables: &[&str]) {
    for table in tables {
        if table.split('.').count() != 2 {
            panic!("UnqualifiedTable: '{table}' must be schema-qualified");
        }

        if let Err(error) = database
            .batch_execute(&format!("TRUNCATE TABLE {} CASCADE", identifier(table)))
            .await
        {
            panic!("could not truncate {table}: {error}");
        }
    }
}

async fn connect_migrated(config: Config) -> Database {
    migrate_test_database().await;
    connect(config)
}

#[expect(
    clippy::panic,
    reason = "an unusable test database URL fails the whole run"
)]
fn connect(config: Config) -> Database {
    match Database::connect(&config) {
        Ok(database) => database,
        Err(error) => panic!("the test database does not connect: {error}"),
    }
}
