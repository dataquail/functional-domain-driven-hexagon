use cqrs::Failure;
use database::{DatabaseError, DatabaseErrorKind, DatabaseFailure, DatabaseUnavailable};
use kernel::ddd::PersistenceUnavailable;
use pretty_assertions::assert_eq;

use crate::database::{translate_database_errors, translate_persistence_unavailable};

fn unique_violation() -> DatabaseFailure {
    DatabaseError::new(DatabaseErrorKind::UniqueViolation, "duplicate key").into()
}

#[test]
fn a_transient_failure_becomes_persistence_unavailable() {
    let failure: Failure<PersistenceUnavailable> =
        translate_database_errors(DatabaseUnavailable::new("connection refused").into());
    assert_eq!(
        failure.expected(),
        Some(&PersistenceUnavailable::new("connection refused"))
    );
}

#[test]
fn a_permanent_failure_and_a_defect_die() {
    let error: Failure<PersistenceUnavailable> = translate_database_errors(unique_violation());
    let defect: Failure<PersistenceUnavailable> =
        translate_database_errors(DatabaseFailure::defect("syntax error"));
    assert!(
        error
            .as_defect()
            .is_some_and(|defect| defect.is::<DatabaseError>())
    );
    assert!(defect.as_defect().is_some());
}

#[test]
fn the_transient_half_alone_hands_a_database_error_back() {
    let kept = translate_persistence_unavailable::<PersistenceUnavailable>(unique_violation());
    assert_eq!(
        kept.map(|error| error.kind).ok(),
        Some(DatabaseErrorKind::UniqueViolation)
    );
    let translated = translate_persistence_unavailable::<PersistenceUnavailable>(
        DatabaseUnavailable::new("down").into(),
    );
    assert!(translated.is_err());
}
