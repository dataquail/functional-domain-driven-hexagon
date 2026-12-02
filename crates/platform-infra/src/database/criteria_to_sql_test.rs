use kernel::ddd::{Criteria, Field, Spec};
use pretty_assertions::assert_eq;

use crate::database::{ColumnMap, SqlValue, UnmappedCriteriaField, criteria_to_where};

struct Row {
    id: String,
    accepted_at: Option<String>,
    revoked_at: Option<String>,
}

const ID: Field<Row, String> = Field::new("id", |row| &row.id);
const ACCEPTED_AT: Field<Row, Option<String>> = Field::new("acceptedAt", |row| &row.accepted_at);
const REVOKED_AT: Field<Row, Option<String>> = Field::new("revokedAt", |row| &row.revoked_at);

const COLUMNS: &ColumnMap = &[
    ("id", "id"),
    ("acceptedAt", "accepted_at"),
    ("revokedAt", "revoked_at"),
];

fn compile(criteria: &Criteria) -> (String, Vec<SqlValue>) {
    let fragment = criteria_to_where(criteria, COLUMNS, 1).unwrap();
    (fragment.text, fragment.params)
}

#[test]
fn compiles_composed_null_checks_to_a_parameter_free_fragment() {
    let is_open = Spec::not(Spec::or([
        Spec::is_not_null(ACCEPTED_AT),
        Spec::is_not_null(REVOKED_AT),
    ]));
    assert_eq!(
        compile(is_open.criteria()),
        (
            r#"(NOT ("accepted_at" IS NOT NULL OR "revoked_at" IS NOT NULL))"#.to_owned(),
            vec![]
        )
    );
}

#[test]
fn parameterizes_eq_values_rather_than_interpolating_them() {
    assert_eq!(
        compile(Spec::eq(ID, "abc").criteria()),
        (
            r#""id" = $1"#.to_owned(),
            vec![SqlValue::Text("abc".to_owned())]
        )
    );
}

#[test]
fn combines_a_key_eq_and_a_variant_into_one_and_fragment() {
    let spec = Spec::and([Spec::eq(ID, "abc"), Spec::is_null(ACCEPTED_AT)]);
    assert_eq!(
        compile(spec.criteria()),
        (
            r#"("id" = $1 AND "accepted_at" IS NULL)"#.to_owned(),
            vec![SqlValue::Text("abc".to_owned())]
        )
    );
}

#[test]
fn compiles_an_empty_conjunction_to_true_and_an_empty_disjunction_to_false() {
    assert_eq!(compile(Spec::and::<Row>([]).criteria()).0, "TRUE");
    assert_eq!(compile(Spec::or::<Row>([]).criteria()).0, "FALSE");
}

#[test]
fn numbers_placeholders_after_the_querys_own_and_qualifies_columns() {
    let spec = Spec::or([Spec::eq(ID, "a"), Spec::eq(ID, "b")]);
    let fragment = criteria_to_where(spec.criteria(), &[("id", "m.id")], 3).unwrap();
    assert_eq!(fragment.text, r#"("m"."id" = $3 OR "m"."id" = $4)"#);
    assert_eq!(fragment.params().len(), 2);
}

#[test]
fn refuses_an_unmapped_field() {
    let result = criteria_to_where(
        Spec::eq(ID, "abc").criteria(),
        &[("acceptedAt", "accepted_at")],
        1,
    );
    assert_eq!(
        result,
        Err(UnmappedCriteriaField {
            field: "id".to_owned()
        })
    );
}
