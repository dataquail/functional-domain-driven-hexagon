use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

use crate::invitation::errors::InvitationMissingError;
use crate::invitation::root::InvitationRoot;

/// Every lookup (by id, by token, the open invitation for an organization and email) is a
/// specification at the call site. Reads are newest first. Which not-found error an absence means
/// depends on the use case, so the caller decides.
#[async_trait]
pub trait InvitationRepository: Send + Sync + 'static {
    async fn insert_one(
        &self,
        invitation: &InvitationRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>>;

    async fn update_one(
        &self,
        invitation: &InvitationRoot,
    ) -> Result<(), Failure<InvitationMissingError>>;

    async fn find_one(
        &self,
        spec: &Specification<InvitationRoot>,
    ) -> Result<Option<InvitationRoot>, Failure<PersistenceUnavailable>>;

    async fn find_many(
        &self,
        spec: &Specification<InvitationRoot>,
    ) -> Result<Vec<InvitationRoot>, Failure<PersistenceUnavailable>>;
}
