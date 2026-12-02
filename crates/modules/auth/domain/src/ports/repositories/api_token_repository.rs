use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

use crate::api_token::errors::ApiTokenMissingError;
use crate::api_token::id::ApiTokenId;
use crate::api_token::root::ApiTokenRoot;

/// `delete_one` soft-revokes; `update_one` and `delete_one` see active tokens only, so a revoked
/// one reads as `ApiTokenNotFound`. `find_many` answers newest first.
#[async_trait]
pub trait ApiTokenRepository: Send + Sync + 'static {
    async fn insert_one(&self, token: &ApiTokenRoot)
    -> Result<(), Failure<PersistenceUnavailable>>;

    async fn find_one(
        &self,
        spec: &Specification<ApiTokenRoot>,
    ) -> Result<Option<ApiTokenRoot>, Failure<PersistenceUnavailable>>;

    async fn find_many(
        &self,
        spec: &Specification<ApiTokenRoot>,
    ) -> Result<Vec<ApiTokenRoot>, Failure<PersistenceUnavailable>>;

    async fn delete_one(&self, id: ApiTokenId) -> Result<(), Failure<ApiTokenMissingError>>;

    async fn update_one(&self, token: &ApiTokenRoot) -> Result<(), Failure<ApiTokenMissingError>>;
}
