use crate::error::{DatabaseError, DatabaseFailure};
use cqrs_core::{Defect, Failure};
use unit_of_work_core::PersistenceUnavailable;

/// The persistence boundary in one step: a permanent `DatabaseError` (a constraint violation a
/// repository failed to translate) and a defect die; a transient `DatabaseUnavailable` becomes
/// the port's `PersistenceUnavailable`, lifted into the port's own error.
pub fn translate_database_errors<E: From<PersistenceUnavailable>>(
    failure: DatabaseFailure,
) -> Failure<E> {
    match failure {
        DatabaseFailure::Unavailable(unavailable) => {
            Failure::Expected(E::from(PersistenceUnavailable::new(unavailable.message)))
        }
        DatabaseFailure::Error(error) => Failure::Defect(Defect::new(error)),
        DatabaseFailure::Defect(defect) => Failure::Defect(Defect::new(defect)),
    }
}

/// The transient half alone, for a repository that gives a `DatabaseError` a domain meaning
/// (`unique_violation` → `UserAlreadyExists`): `Ok` hands that error back to it.
pub fn translate_persistence_unavailable<E: From<PersistenceUnavailable>>(
    failure: DatabaseFailure,
) -> Result<DatabaseError, Failure<E>> {
    match failure {
        DatabaseFailure::Error(error) => Ok(error),
        other => Err(translate_database_errors(other)),
    }
}
