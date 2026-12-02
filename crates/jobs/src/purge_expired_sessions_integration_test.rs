use database::Database;
use database::testing::{test_database, truncate};
use pretty_assertions::assert_eq;

use crate::purge_expired_sessions;

const USER_ID: &str = "11111111-1111-1111-1111-111111111111";

async fn reset() -> Database {
    let database = test_database().await;
    truncate(&database, &["auth.sessions", "user.users"]).await;
    database
        .batch_execute(&format!(
            "INSERT INTO \"user\".users (id, email, country, street, postal_code, created_at, updated_at)
             VALUES ('{USER_ID}', 'admin@example.com', 'N/A', 'N/A', 'N/A', now(), now())"
        ))
        .await
        .unwrap();
    database
}

async fn seed_session(database: &Database, id: &str, expires_at: &str, revoked_at: &str) {
    database
        .batch_execute(&format!(
            "INSERT INTO auth.sessions
               (id, user_id, subject, expires_at, absolute_expires_at, revoked_at, created_at, last_used_at)
             VALUES ('{id}', '{USER_ID}', 'identity-sub', {expires_at}::timestamptz,
                     {expires_at}::timestamptz + interval '1 day', ({revoked_at})::timestamptz, now(), now())"
        ))
        .await
        .unwrap();
}

async fn session_ids(database: &Database) -> Vec<String> {
    database
        .rows::<(String,)>("SELECT id::text FROM auth.sessions ORDER BY id", &[])
        .await
        .unwrap()
        .into_iter()
        .map(|(id,)| id)
        .collect()
}

const PAST: &str = "'1999-01-01T00:00:00Z'";
const FUTURE: &str = "'2099-01-01T00:00:00Z'";
const NOT_REVOKED: &str = "NULL";

#[tokio::test]
async fn deletes_rows_whose_expires_at_has_passed_and_keeps_still_valid_rows() {
    let database = reset().await;
    seed_session(
        &database,
        "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
        PAST,
        NOT_REVOKED,
    )
    .await;
    seed_session(
        &database,
        "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
        FUTURE,
        NOT_REVOKED,
    )
    .await;

    let result = purge_expired_sessions(&database).await.unwrap();

    assert_eq!(result.rows_purged, 1);
    assert_eq!(
        session_ids(&database).await,
        ["bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb"]
    );
}

#[tokio::test]
async fn deletes_revoked_rows_past_the_7_day_grace_and_keeps_recent_and_unrevoked_ones() {
    let database = reset().await;
    seed_session(
        &database,
        "cccccccc-cccc-cccc-cccc-cccccccccccc",
        FUTURE,
        PAST,
    )
    .await;
    seed_session(
        &database,
        "dddddddd-dddd-dddd-dddd-dddddddddddd",
        FUTURE,
        "now() - interval '1 hour'",
    )
    .await;
    seed_session(
        &database,
        "eeeeeeee-eeee-eeee-eeee-eeeeeeeeeeee",
        FUTURE,
        NOT_REVOKED,
    )
    .await;

    let result = purge_expired_sessions(&database).await.unwrap();

    assert_eq!(result.rows_purged, 1);
    assert_eq!(
        session_ids(&database).await,
        [
            "dddddddd-dddd-dddd-dddd-dddddddddddd",
            "eeeeeeee-eeee-eeee-eeee-eeeeeeeeeeee"
        ]
    );
}

#[tokio::test]
async fn purges_nothing_more_when_the_job_runs_twice() {
    let database = reset().await;
    seed_session(
        &database,
        "ffffffff-ffff-ffff-ffff-ffffffffffff",
        PAST,
        NOT_REVOKED,
    )
    .await;

    let first = purge_expired_sessions(&database).await.unwrap();
    let second = purge_expired_sessions(&database).await.unwrap();

    assert_eq!([first.rows_purged, second.rows_purged], [1, 0]);
}

#[tokio::test]
async fn is_a_no_op_when_there_are_no_sessions_to_purge() {
    let database = reset().await;

    let result = purge_expired_sessions(&database).await.unwrap();

    assert_eq!(result.rows_purged, 0);
    assert!(session_ids(&database).await.is_empty());
}
