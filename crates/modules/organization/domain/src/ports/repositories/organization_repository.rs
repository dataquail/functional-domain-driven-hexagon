use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

use crate::organization::errors::OrganizationMissingError;
use crate::organization::root::OrganizationRoot;

/// Persists the aggregate and reads it back by a specification: the restore path reads
/// the tombstone by `with_id` alone, every other flow adds `not_deleted`. Absence is `None`;
/// turning it into `OrganizationNotFound` is the caller's job.
#[async_trait]
pub trait OrganizationRepository: Send + Sync + 'static {
    async fn insert_one(
        &self,
        organization: &OrganizationRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>>;

    async fn update_one(
        &self,
        organization: &OrganizationRoot,
    ) -> Result<(), Failure<OrganizationMissingError>>;

    async fn find_one(
        &self,
        spec: &Specification<OrganizationRoot>,
    ) -> Result<Option<OrganizationRoot>, Failure<PersistenceUnavailable>>;
}
