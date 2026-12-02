use async_trait::async_trait;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, Specification, UserId};

use crate::membership::errors::MembershipMissingError;
use crate::membership::root::MembershipRoot;

/// `insert_one` is idempotent: a pair already present is a no-op. `delete_one` answers
/// `MembershipNotFound` when there is nothing to remove, which removing and leaving surface.
#[async_trait]
pub trait MembershipRepository: Send + Sync + 'static {
    async fn insert_one(
        &self,
        membership: &MembershipRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>>;

    async fn delete_one(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<(), Failure<MembershipMissingError>>;

    async fn find_one(
        &self,
        spec: &Specification<MembershipRoot>,
    ) -> Result<Option<MembershipRoot>, Failure<PersistenceUnavailable>>;
}
