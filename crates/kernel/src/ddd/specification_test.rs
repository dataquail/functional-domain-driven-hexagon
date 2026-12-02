use pretty_assertions::assert_eq;

use crate::ddd::{Criteria, Field, Scalar, Spec};

#[derive(Debug, Clone)]
struct Row {
    id: String,
    accepted_at: Option<String>,
    revoked_at: Option<String>,
}

const ID: Field<Row, String> = Field::new("id", |row| &row.id);
const ACCEPTED_AT: Field<Row, Option<String>> = Field::new("acceptedAt", |row| &row.accepted_at);
const REVOKED_AT: Field<Row, Option<String>> = Field::new("revokedAt", |row| &row.revoked_at);

fn open() -> Row {
    Row {
        id: "1".to_owned(),
        accepted_at: None,
        revoked_at: None,
    }
}

#[test]
fn eq_matches_by_field_and_records_an_eq_criterion() {
    let with_id = Spec::eq(ID, "abc");
    assert!(with_id.is_satisfied_by(&Row {
        id: "abc".to_owned(),
        ..open()
    }));
    assert!(!with_id.is_satisfied_by(&Row {
        id: "xyz".to_owned(),
        ..open()
    }));
    assert_eq!(
        with_id.criteria(),
        &Criteria::Eq {
            field: "id",
            value: Scalar::Text("abc".to_owned())
        }
    );
}

#[test]
fn is_null_and_is_not_null_read_a_none_field_as_null() {
    let accepted = Spec::is_not_null(ACCEPTED_AT);
    assert!(accepted.is_satisfied_by(&Row {
        accepted_at: Some("2026-01-01".to_owned()),
        ..open()
    }));
    assert!(!accepted.is_satisfied_by(&open()));
    assert!(Spec::is_null(ACCEPTED_AT).is_satisfied_by(&open()));
    assert_eq!(
        accepted.criteria(),
        &Criteria::IsNotNull {
            field: "acceptedAt"
        }
    );
}

#[test]
fn and_or_not_compose_both_the_predicate_and_the_criteria() {
    let is_open = Spec::not(Spec::or([
        Spec::is_not_null(ACCEPTED_AT),
        Spec::is_not_null(REVOKED_AT),
    ]));

    assert!(is_open.is_satisfied_by(&open()));
    assert!(!is_open.is_satisfied_by(&Row {
        accepted_at: Some("2026-01-01".to_owned()),
        ..open()
    }));
    assert!(!is_open.is_satisfied_by(&Row {
        revoked_at: Some("2026-01-01".to_owned()),
        ..open()
    }));
    assert_eq!(
        is_open.criteria(),
        &Criteria::Not(Box::new(Criteria::Or(vec![
            Criteria::IsNotNull {
                field: "acceptedAt"
            },
            Criteria::IsNotNull { field: "revokedAt" },
        ])))
    );
}

#[test]
fn an_empty_conjunction_holds_and_an_empty_disjunction_does_not() {
    assert!(Spec::and::<Row>([]).is_satisfied_by(&open()));
    assert!(!Spec::or::<Row>([]).is_satisfied_by(&open()));
}
