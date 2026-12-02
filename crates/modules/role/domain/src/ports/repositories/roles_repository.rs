use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

use crate::roles::root::RolesRoot;

/// Multi-row persistence: one `platform.roles` row per granted role, keyed on the user. No rows
/// reconstitute nothing, so `find_one` answers `None` and the caller starts from
/// `root_ops::empty`.
#[async_trait]
pub trait RolesRepository: Send + Sync + 'static {
    async fn upsert_one(&self, roles: &RolesRoot) -> Result<(), Failure<PersistenceUnavailable>>;

    async fn find_one(
        &self,
        spec: &Specification<RolesRoot>,
    ) -> Result<Option<RolesRoot>, Failure<PersistenceUnavailable>>;
}
