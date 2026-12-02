use pretty_assertions::assert_eq;

use crate::error::{DatabaseErrorKind, DatabaseFailure, classify, is_transient_code};

fn classified(code: Option<&str>, connection_failure: bool) -> DatabaseFailure {
    classify(
        code,
        connection_failure,
        Some("todos_pkey".to_owned()),
        "driver says no".to_owned(),
        Box::new(std::io::Error::other("pg")),
    )
}

#[test]
fn maps_a_unique_violation_to_a_permanent_database_error_naming_its_constraint() {
    let DatabaseFailure::Error(error) = classified(Some("23505"), false) else {
        panic!("expected a DatabaseError");
    };

    assert_eq!(error.kind, DatabaseErrorKind::UniqueViolation);
    assert_eq!(error.kind.as_str(), "unique_violation");
    assert_eq!(error.constraint.as_deref(), Some("todos_pkey"));
}

#[test]
fn maps_sqlstate_23503_to_a_foreign_key_violation() {
    let DatabaseFailure::Error(error) = classified(Some("23503"), false) else {
        panic!("expected a DatabaseError");
    };

    assert_eq!(error.kind, DatabaseErrorKind::ForeignKeyViolation);
}

#[test]
fn treats_a_constraint_the_application_has_no_vocabulary_for_as_a_defect() {
    assert!(classified(Some("23502"), false).is_defect());
    assert!(classified(Some("23514"), false).is_defect());
}

#[test]
fn treats_a_syntax_error_as_a_defect() {
    assert!(classified(Some("42601"), false).is_defect());
}

#[test]
fn maps_connection_and_resource_classes_to_database_unavailable() {
    for code in [
        "08006", "08001", "57P01", "57P03", "53300", "40001", "40P01", "55P03", "57014",
    ] {
        assert!(
            matches!(
                classified(Some(code), false),
                DatabaseFailure::Unavailable(_)
            ),
            "{code} should be transient"
        );
    }
}

#[test]
fn maps_a_failure_the_server_never_answered_to_database_unavailable() {
    assert!(matches!(
        classified(None, true),
        DatabaseFailure::Unavailable(_)
    ));
    assert!(classified(None, false).is_defect());
}

#[test]
fn does_not_treat_other_57_codes_as_transient() {
    assert!(!is_transient_code("57000"));
    assert!(!is_transient_code("22001"));
}

#[test]
fn reads_a_translated_failure_as_the_drivers_message_named_by_its_kind() {
    let permanent = classified(Some("23505"), false);
    let transient = classified(Some("08006"), false);

    assert_eq!(permanent.to_string(), "DatabaseError: driver says no");
    assert_eq!(transient.to_string(), "DatabaseUnavailable: driver says no");

    let DatabaseFailure::Error(error) = permanent else {
        panic!("expected a DatabaseError");
    };
    assert_eq!(error.message(), "driver says no");
}
