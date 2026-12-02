use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

use crate::organization_roles::root::OrganizationRolesRoot;

/// One row per held role. `find_one` reconstitutes one aggregate from the matched rows, or `None`
/// when there are none; the caller starts from `root_ops::empty`, which the repository cannot
/// synthesize from zero rows.
#[async_trait]
pub trait OrganizationRolesRepository: Send + Sync + 'static {
    async fn upsert_one(
        &self,
        organization_roles: &OrganizationRolesRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>>;

    async fn find_one(
        &self,
        spec: &Specification<OrganizationRolesRoot>,
    ) -> Result<Option<OrganizationRolesRoot>, Failure<PersistenceUnavailable>>;
}
