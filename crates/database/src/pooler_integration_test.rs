use pretty_assertions::assert_eq;
use uuid::Uuid;

use crate::Database;
use crate::StatementMode;
use crate::error::DatabaseFailure;
use crate::testing::{test_pooled_database, truncate};

const FIRST: Uuid = Uuid::from_u128(0xcccc_0000_0000_0000_0000_0000_0000_0001);
const SECOND: Uuid = Uuid::from_u128(0xcccc_0000_0000_0000_0000_0000_0000_0002);

async fn seeded() -> Database {
    let database = test_pooled_database().await;
    truncate(&database, &["platform.roles", "user.users"]).await;

    for id in [FIRST, SECOND] {
        database
            .exec(
                r#"INSERT INTO "user".users (id, email) VALUES ($1, $2)"#,
                &[&id, &format!("{id}@example.com")],
            )
            .await
            .unwrap();
    }

    database
}

async fn insert_role(database: &Database, user_id: Uuid) -> Result<u64, DatabaseFailure> {
    database
        .exec(
            "INSERT INTO platform.roles (user_id, role) VALUES ($1, 'super_admin')",
            &[&user_id],
        )
        .await
}

async fn role_count(database: &Database) -> i64 {
    let (count,): (i64,) = database
        .row("SELECT count(*) FROM platform.roles", &[])
        .await
        .unwrap();
    count
}

async fn named_statements(database: &Database) -> i64 {
    let (count,): (i64,) = database
        .row("SELECT count(*) FROM pg_prepared_statements", &[])
        .await
        .unwrap();
    count
}

#[tokio::test]
async fn sends_unnamed_statements_from_a_pool_of_two() {
    let database = seeded().await;

    assert_eq!(database.settings().statement_mode, StatementMode::Unnamed);
    assert_eq!(database.settings().max_connections, 2);
    assert_eq!(named_statements(&database).await, 0);
}

#[tokio::test]
async fn repeats_a_statement_without_a_named_prepared_statement_to_reuse() {
    let database = seeded().await;

    let mut counts = Vec::new();
    for _ in 0..3 {
        counts.push(role_count(&database).await);
    }

    assert_eq!(counts, [0, 0, 0]);
}

#[tokio::test]
async fn commits_a_transaction_with_a_nested_savepoint() {
    let database = seeded().await;

    database
        .with_transaction(async {
            insert_role(&database, FIRST).await?;
            database
                .with_transaction(async { insert_role(&database, SECOND).await })
                .await??;
            Ok::<_, DatabaseFailure>(())
        })
        .await
        .unwrap()
        .unwrap();

    assert_eq!(role_count(&database).await, 2);
}

#[tokio::test]
async fn runs_concurrent_statements_on_its_two_connections() {
    let database = seeded().await;

    let counts = tokio::join!(
        role_count(&database),
        role_count(&database),
        role_count(&database),
        role_count(&database),
    );

    assert_eq!(counts, (0, 0, 0, 0));
}
