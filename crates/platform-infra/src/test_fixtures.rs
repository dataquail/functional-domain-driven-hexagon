use cqrs::Event;
use database::testing::{test_database, test_pooled_database, truncate};
use database::{Database, DatabaseFailure};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const OUTER: Uuid = Uuid::from_u128(0xaaaa_0000_0000_0000_0000_0000_0000_0001);
pub const INNER: Uuid = Uuid::from_u128(0xaaaa_0000_0000_0000_0000_0000_0000_0002);
pub const MARKER: Uuid = Uuid::from_u128(0xbbbb_0000_0000_0000_0000_0000_0000_0001);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "PostCommitTestEvent")]
pub struct PostCommitTestEvent {
    pub marker: String,
}

impl Event for PostCommitTestEvent {
    const TAG: &'static str = "PostCommitTestEvent";
}

pub fn post_commit_event() -> cqrs::AnyEvent {
    PostCommitTestEvent {
        marker: "x".to_owned(),
    }
    .into()
}

pub async fn emptied(tables: &[&str]) -> Database {
    let database = test_database().await;
    truncate(&database, tables).await;
    database
}

pub async fn emptied_pooled(tables: &[&str]) -> Database {
    let database = test_pooled_database().await;
    truncate(&database, tables).await;
    database
}

pub async fn insert_user(database: &Database, id: Uuid) -> Result<(), DatabaseFailure> {
    database
        .exec(
            r#"INSERT INTO "user".users (id, email, created_at, updated_at) VALUES ($1, $2, now(), now())"#,
            &[&id, &format!("{id}@example.com")],
        )
        .await
        .map(|_| ())
}

pub async fn user_ids(database: &Database) -> Vec<Uuid> {
    let rows: Vec<(Uuid,)> = database
        .rows(r#"SELECT id FROM "user".users ORDER BY id"#, &[])
        .await
        .unwrap();
    rows.into_iter().map(|(id,)| id).collect()
}
