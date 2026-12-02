//! `describeIntegration`: a repository or query test against the real test database.

use database::Database;
use database::testing::{test_database, truncate};
use uuid::Uuid;

/// The test database with `tables` emptied. Each call opens a fresh pool, because a pool is bound
/// to the runtime of the `#[tokio::test]` that opened it.
pub async fn integration_database(tables: &[&str]) -> Database {
    let database = test_database().await;
    truncate(&database, tables).await;
    database
}

/// Inserts a `"user".users` row by raw SQL, for tests of tables that reference it but whose module
/// has no business naming the user module.
#[expect(
    clippy::panic,
    reason = "a seed that cannot run is a broken test, not a result"
)]
pub async fn seed_user(database: &Database, id: Uuid, email: &str) {
    if let Err(error) = database
        .exec(
            r#"INSERT INTO "user".users (id, email, country, street, postal_code, created_at, updated_at)
               VALUES ($1, $2, 'USA', '1 St', '12345', now(), now())"#,
            &[&id, &email],
        )
        .await
    {
        panic!("could not seed user {id}: {error}");
    }
}
