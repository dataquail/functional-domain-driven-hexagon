use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserLookupView {
    pub user_id: UserId,
    pub email: String,
}

/// The user module, asked for each member's email: cross-schema SQL is banned (ADR-0020).
#[async_trait]
pub trait UsersLookup: Send + Sync + 'static {
    async fn find_by_ids(
        &self,
        ids: &[UserId],
    ) -> Result<Vec<UserLookupView>, Failure<PersistenceUnavailable>>;
}
