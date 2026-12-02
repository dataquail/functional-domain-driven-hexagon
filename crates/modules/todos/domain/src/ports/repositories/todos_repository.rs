use async_trait::async_trait;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, Specification};

use crate::todo::errors::TodoMissingError;
use crate::todo::id::TodoId;
use crate::todo::root::TodoRoot;

/// Every read is org-scoped: a caller pins the organization in the spec (`with_id` and
/// `for_organization`), so a row in another organization reads as `None`. `update_one` and
/// `delete_one` filter on the organization too; a miss is `TodoNotFound`.
#[async_trait]
pub trait TodosRepository: Send + Sync + 'static {
    async fn insert_one(&self, todo: &TodoRoot) -> Result<(), Failure<PersistenceUnavailable>>;

    async fn update_one(&self, todo: &TodoRoot) -> Result<(), Failure<TodoMissingError>>;

    async fn delete_one(
        &self,
        organization_id: OrganizationId,
        id: TodoId,
    ) -> Result<(), Failure<TodoMissingError>>;

    async fn find_one(
        &self,
        spec: &Specification<TodoRoot>,
    ) -> Result<Option<TodoRoot>, Failure<PersistenceUnavailable>>;
}
