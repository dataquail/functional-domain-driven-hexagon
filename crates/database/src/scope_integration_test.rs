use std::time::Duration;

use pretty_assertions::assert_eq;
use uuid::Uuid;

use crate::error::DatabaseFailure;
use crate::testing::{test_database, truncate};
use crate::{ConnectionScope, Database};

const OUTER: Uuid = Uuid::from_u128(0xaaaa_0000_0000_0000_0000_0000_0000_0001);
const INNER: Uuid = Uuid::from_u128(0xaaaa_0000_0000_0000_0000_0000_0000_0002);

async fn emptied() -> Database {
    let database = test_database().await;
    truncate(&database, &["user.users"]).await;
    database
}

async fn insert(database: &Database, id: Uuid) -> Result<(), DatabaseFailure> {
    database
        .exec(
            r#"INSERT INTO "user".users (id, email) VALUES ($1, $2)"#,
            &[&id, &format!("{id}@example.com")],
        )
        .await
        .map(|_| ())
}

async fn seeded(database: &Database) -> Vec<Uuid> {
    let rows: Vec<(Uuid,)> = database
        .rows(r#"SELECT id FROM "user".users ORDER BY id"#, &[])
        .await
        .unwrap();
    rows.into_iter().map(|(id,)| id).collect()
}

#[tokio::test]
async fn a_nested_transaction_commits_together_with_the_outer_one() {
    let database = emptied().await;

    let outcome = database
        .with_transaction(async {
            insert(&database, OUTER).await?;
            database
                .with_transaction(async { insert(&database, INNER).await })
                .await??;
            Ok::<_, DatabaseFailure>(())
        })
        .await
        .unwrap();

    assert!(outcome.is_ok());
    assert_eq!(seeded(&database).await, [OUTER, INNER]);
}

#[tokio::test]
async fn statements_inside_join_the_ambient_transaction_and_are_invisible_outside_until_commit() {
    let database = emptied().await;
    let outside = database.clone();

    database
        .with_transaction(async {
            insert(&database, OUTER).await?;
            assert!(database.in_transaction());

            let seen_outside = tokio::spawn(async move { seeded(&outside).await })
                .await
                .unwrap();
            assert!(seen_outside.is_empty());
            Ok::<_, DatabaseFailure>(())
        })
        .await
        .unwrap()
        .unwrap();

    assert!(!database.in_transaction());
    assert_eq!(seeded(&database).await, [OUTER]);
}

#[tokio::test]
async fn a_failure_after_a_nested_transaction_rolls_the_nested_write_back_too() {
    let database = emptied().await;

    let outcome = database
        .with_transaction(async {
            insert(&database, OUTER).await.map_err(|_| "insert")?;
            database
                .with_transaction(async { insert(&database, INNER).await.map_err(|_| "insert") })
                .await
                .map_err(|_| "savepoint")??;
            Err::<(), _>("boom")
        })
        .await
        .unwrap();

    assert_eq!(outcome, Err("boom"));
    assert!(seeded(&database).await.is_empty());
}

#[tokio::test]
async fn a_caught_nested_failure_rolls_back_only_the_savepoint_while_the_outer_commits() {
    let database = emptied().await;

    database
        .with_transaction(async {
            insert(&database, OUTER).await?;

            let nested = database
                .with_transaction(async {
                    insert(&database, INNER).await.map_err(|_| "insert")?;
                    Err::<(), _>("nested boom")
                })
                .await?;
            assert_eq!(nested, Err("nested boom"));
            Ok::<_, DatabaseFailure>(())
        })
        .await
        .unwrap()
        .unwrap();

    assert_eq!(seeded(&database).await, [OUTER]);
}

#[tokio::test]
async fn a_statement_error_rolled_back_to_its_savepoint_leaves_the_outer_transaction_usable() {
    let database = emptied().await;

    database
        .with_transaction(async {
            insert(&database, OUTER).await?;
            let duplicate = database
                .with_transaction(async { insert(&database, OUTER).await })
                .await?;
            assert!(matches!(duplicate, Err(DatabaseFailure::Error(_))));
            insert(&database, INNER).await
        })
        .await
        .unwrap()
        .unwrap();

    assert_eq!(seeded(&database).await, [OUTER, INNER]);
}

#[tokio::test]
async fn committing_after_a_swallowed_statement_error_is_a_defect_and_rolls_back() {
    let database = emptied().await;
    let transaction = database.begin().await.unwrap();

    transaction
        .run(async {
            insert(&database, OUTER).await.unwrap();
            assert!(insert(&database, OUTER).await.is_err());
        })
        .await;

    let failure = transaction.commit().await.unwrap_err();

    assert!(
        failure
            .to_string()
            .contains("COMMIT rolled back an aborted transaction")
    );
    assert!(seeded(&database).await.is_empty());
}

#[tokio::test]
async fn explicit_savepoints_release_and_roll_back_innermost_first() {
    let database = emptied().await;
    let transaction = database.begin().await.unwrap();

    transaction
        .run(async {
            insert(&database, OUTER).await.unwrap();
            let kept = transaction.savepoint().await.unwrap();
            let discarded = transaction.savepoint().await.unwrap();
            assert_eq!((kept.depth(), discarded.depth()), (1, 2));
            insert(&database, INNER).await.unwrap();
            discarded.rollback().await.unwrap();
            kept.release().await.unwrap();
        })
        .await;
    transaction.commit().await.unwrap();

    assert_eq!(seeded(&database).await, [OUTER]);
}

#[tokio::test]
async fn a_savepoint_dropped_unfinished_breaks_the_transaction() {
    let database = emptied().await;
    let transaction = database.begin().await.unwrap();

    drop(transaction.savepoint().await.unwrap());

    let statement = transaction.run(insert(&database, OUTER)).await.unwrap_err();
    assert!(statement.is_defect());
    assert!(transaction.commit().await.unwrap_err().is_defect());
    assert!(seeded(&database).await.is_empty());
}

#[tokio::test]
async fn a_transaction_dropped_unfinished_rolls_back() {
    let database = emptied().await;

    {
        let transaction = database.begin().await.unwrap();
        transaction.run(insert(&database, OUTER)).await.unwrap();
    }

    assert!(seeded(&database).await.is_empty());
}

#[tokio::test]
async fn a_cancelled_task_rolls_its_transaction_back() {
    let database = emptied().await;
    let worker = database.clone();

    let task = tokio::spawn(async move {
        worker
            .with_transaction(async {
                insert(&worker, OUTER).await?;
                tokio::time::sleep(Duration::from_secs(3600)).await;
                Ok::<_, DatabaseFailure>(())
            })
            .await
    });

    tokio::time::sleep(Duration::from_millis(200)).await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());

    assert!(seeded(&database).await.is_empty());
}

#[tokio::test]
async fn a_scope_of_another_database_is_not_joined() {
    let database = emptied().await;
    let other = test_database().await;
    let transaction = other.begin().await.unwrap();

    transaction
        .run(async {
            assert!(ConnectionScope::current().is_some());
            assert!(!database.in_transaction());
            insert(&database, OUTER).await.unwrap();
        })
        .await;
    transaction.rollback().await.unwrap();

    assert_eq!(seeded(&database).await, [OUTER]);
}
