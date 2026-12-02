use pretty_assertions::assert_eq;
use uuid::Uuid;

use crate::error::{DatabaseErrorKind, DatabaseFailure};
use crate::testing::{test_database, truncate};
use crate::{Database, text_array, uuid_array};

const FIRST: Uuid = Uuid::from_u128(0xdddd_0000_0000_0000_0000_0000_0000_0001);
const SECOND: Uuid = Uuid::from_u128(0xdddd_0000_0000_0000_0000_0000_0000_0002);

async fn emptied() -> Database {
    let database = test_database().await;
    truncate(&database, &["user.users"]).await;
    database
}

async fn insert_user(database: &Database, id: Uuid, email: &str) -> Result<u64, DatabaseFailure> {
    database
        .exec(
            r#"INSERT INTO "user".users (id, email) VALUES ($1, $2)"#,
            &[&id, &email],
        )
        .await
}

#[tokio::test]
async fn exec_answers_the_number_of_rows_affected() {
    let database = emptied().await;
    insert_user(&database, FIRST, "a@example.com")
        .await
        .unwrap();
    insert_user(&database, SECOND, "b@example.com")
        .await
        .unwrap();

    let updated = database
        .exec(r#"UPDATE "user".users SET country = $1"#, &[&"NL"])
        .await
        .unwrap();

    assert_eq!(updated, 2);
}

#[tokio::test]
async fn reads_rows_maybe_row_and_row() {
    let database = emptied().await;
    insert_user(&database, FIRST, "a@example.com")
        .await
        .unwrap();

    let emails: Vec<(String,)> = database
        .rows(r#"SELECT email FROM "user".users"#, &[])
        .await
        .unwrap();
    assert_eq!(emails, [("a@example.com".to_owned(),)]);

    let missing: Option<(String,)> = database
        .maybe_row(
            r#"SELECT email FROM "user".users WHERE id = $1"#,
            &[&SECOND],
        )
        .await
        .unwrap();
    assert_eq!(missing, None);

    let (count,): (i64,) = database
        .row(r#"SELECT count(*) FROM "user".users"#, &[])
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn row_is_a_defect_when_the_statement_matches_nothing() {
    let database = emptied().await;

    let failure = database
        .row::<(String,)>(r#"SELECT email FROM "user".users"#, &[])
        .await
        .unwrap_err();

    assert!(failure.is_defect());
    assert!(failure.to_string().contains("expected one row"));
}

#[tokio::test]
async fn reports_a_unique_violation_with_its_constraint_name() {
    let database = emptied().await;
    insert_user(&database, FIRST, "a@example.com")
        .await
        .unwrap();

    let failure = insert_user(&database, SECOND, "a@example.com")
        .await
        .unwrap_err();

    let DatabaseFailure::Error(error) = failure else {
        panic!("expected a DatabaseError, got {failure:?}");
    };
    assert_eq!(error.kind, DatabaseErrorKind::UniqueViolation);
    assert_eq!(error.constraint.as_deref(), Some("users_email_unique"));
}

#[tokio::test]
async fn reports_a_foreign_key_violation_with_its_constraint_name() {
    let database = emptied().await;

    let failure = database
        .exec(
            "INSERT INTO platform.roles (user_id, role) VALUES ($1, 'super_admin')",
            &[&FIRST],
        )
        .await
        .unwrap_err();

    let DatabaseFailure::Error(error) = failure else {
        panic!("expected a DatabaseError, got {failure:?}");
    };
    assert_eq!(error.kind, DatabaseErrorKind::ForeignKeyViolation);
    assert_eq!(
        error.constraint.as_deref(),
        Some("roles_user_id_users_id_fk")
    );
}

#[tokio::test]
async fn a_not_null_violation_is_a_defect() {
    let database = emptied().await;

    let failure = database
        .exec(r#"INSERT INTO "user".users (id) VALUES ($1)"#, &[&FIRST])
        .await
        .unwrap_err();

    assert!(failure.is_defect());
}

#[tokio::test]
async fn binds_an_empty_array_typed_by_its_element() {
    let database = emptied().await;
    insert_user(&database, FIRST, "a@example.com")
        .await
        .unwrap();

    let none: Vec<(Uuid,)> = database
        .rows(
            r#"SELECT id FROM "user".users WHERE id = ANY($1::uuid[])"#,
            &[&uuid_array([])],
        )
        .await
        .unwrap();
    assert!(none.is_empty());

    let found: Vec<(Uuid,)> = database
        .rows(
            r#"SELECT id FROM "user".users WHERE email = ANY($1::text[])"#,
            &[&text_array(["a@example.com"])],
        )
        .await
        .unwrap();
    assert_eq!(found, [(FIRST,)]);
}

#[tokio::test]
async fn an_unreachable_server_is_database_unavailable() {
    let config = crate::Config::new("postgres://postgres:postgres@127.0.0.1:1/nothing_test");
    let database = Database::connect(&config).unwrap();

    let failure = database.exec("SELECT 1", &[]).await.unwrap_err();

    assert!(
        matches!(failure, DatabaseFailure::Unavailable(_)),
        "got {failure:?}"
    );
}
