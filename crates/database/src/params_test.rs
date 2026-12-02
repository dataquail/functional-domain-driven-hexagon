use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::identifier::identifier;
use crate::params::{SqlParam, jsonb, text_array, uuid_array};
use crate::{Database, Type};

#[test]
fn names_the_postgres_type_of_each_parameter() {
    let params: [&dyn SqlParam; 6] = [
        &Uuid::nil(),
        &"text",
        &7_i32,
        &OffsetDateTime::UNIX_EPOCH,
        &Some(true),
        &None::<i64>,
    ];

    let types: Vec<Type> = params.iter().map(|param| param.pg_type()).collect();

    assert_eq!(
        types,
        [
            Type::UUID,
            Type::TEXT,
            Type::INT4,
            Type::TIMESTAMPTZ,
            Type::BOOL,
            Type::INT8
        ]
    );
}

#[test]
fn types_an_empty_array_by_its_element() {
    assert_eq!(uuid_array([]).pg_type(), Type::UUID_ARRAY);
    assert_eq!(text_array(Vec::<String>::new()).pg_type(), Type::TEXT_ARRAY);
}

#[test]
fn encodes_any_serialisable_value_as_jsonb() -> Result<(), serde_json::Error> {
    let payload = jsonb(&serde_json::json!({ "a": 1 }))?;

    assert_eq!(payload.pg_type(), Type::JSONB);
    assert_eq!(payload.0["a"], 1);
    Ok(())
}

#[test]
fn quotes_each_qualifier_of_an_identifier() {
    assert_eq!(identifier("user.users"), "\"user\".\"users\"");
    assert_eq!(identifier("we\"ird"), "\"we\"\"ird\"");
}

fn assert_send<T: Send>(_: T) {}

#[expect(
    dead_code,
    reason = "compile-time proof that statements can cross an await in a Send task"
)]
fn statements_are_send(database: &Database) {
    assert_send(database.rows::<(i32,)>("SELECT 1", &[]));
    assert_send(database.exec("SELECT 1", &[&1_i32]));
    assert_send(database.with_transaction(async { Ok::<_, ()>(()) }));
}
