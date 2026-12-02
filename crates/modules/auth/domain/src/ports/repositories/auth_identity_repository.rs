use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

use crate::auth_identity::root::AuthIdentityRoot;

#[async_trait]
pub trait AuthIdentityRepository: Send + Sync + 'static {
    async fn find_one(
        &self,
        spec: &Specification<AuthIdentityRoot>,
    ) -> Result<Option<AuthIdentityRoot>, Failure<PersistenceUnavailable>>;

    async fn insert_one(
        &self,
        identity: &AuthIdentityRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>>;
}
