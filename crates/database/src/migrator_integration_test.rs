use pretty_assertions::assert_eq;

use crate::migrator::{
    HISTORY_TABLE, MIGRATIONS, MODULE_SCHEMAS, reset_and_migrate, run_migrations,
};
use crate::testing::{migrate_test_database, test_database, test_database_config, truncate};
use crate::{Database, text_array};

async fn module_schemas(database: &Database) -> Vec<String> {
    let rows: Vec<(String,)> = database
        .rows(
            "SELECT schema_name::text FROM information_schema.schemata
             WHERE schema_name = ANY($1::text[]) ORDER BY schema_name",
            &[&text_array(MODULE_SCHEMAS)],
        )
        .await
        .unwrap();

    rows.into_iter().map(|(name,)| name).collect()
}

#[tokio::test]
async fn replays_every_module_schema_onto_an_emptied_database() {
    let database = test_database().await;
    truncate(&database, &["todos.todos"]).await;

    let mut expected: Vec<String> = MODULE_SCHEMAS.iter().map(|s| (*s).to_owned()).collect();
    expected.sort();
    assert_eq!(module_schemas(&database).await, expected);

    let (count,): (i64,) = database
        .row("SELECT count(*) FROM todos.todos", &[])
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn records_every_migration_and_applies_nothing_twice() {
    migrate_test_database().await;
    let database = Database::connect(&test_database_config()).unwrap();

    let history: Vec<(i32, String)> = database
        .rows(
            &format!("SELECT migration_id, name FROM {HISTORY_TABLE} ORDER BY migration_id"),
            &[],
        )
        .await
        .unwrap();
    let expected: Vec<(i32, String)> = MIGRATIONS
        .iter()
        .map(|m| (m.id, m.name.to_owned()))
        .collect();
    assert_eq!(history, expected);

    assert!(run_migrations(&database).await.unwrap().is_empty());
}

#[tokio::test]
async fn reset_drops_every_module_schema_and_reapplies_everything() {
    let database = test_database().await;
    database
        .exec(
            r#"INSERT INTO "user".users (email) VALUES ('stale@example.com')"#,
            &[],
        )
        .await
        .unwrap();

    let applied = reset_and_migrate(&database).await.unwrap();

    assert_eq!(applied.len(), MIGRATIONS.len());
    let (count,): (i64,) = database
        .row(r#"SELECT count(*) FROM "user".users"#, &[])
        .await
        .unwrap();
    assert_eq!(count, 0);
}
