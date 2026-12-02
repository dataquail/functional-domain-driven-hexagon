use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

use crate::subscription::errors::InsertSubscriptionError;
use crate::subscription::root::SubscriptionRoot;

/// Persists the aggregate and reads it back by a specification (by organization, by Stripe
/// subscription id). Absence is `None`; turning it into `SubscriptionNotFound` is the caller's.
#[async_trait]
pub trait SubscriptionRepository: Send + Sync + 'static {
    async fn insert_one(
        &self,
        subscription: &SubscriptionRoot,
    ) -> Result<(), Failure<InsertSubscriptionError>>;

    async fn update_one(
        &self,
        subscription: &SubscriptionRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>>;

    async fn find_one(
        &self,
        spec: &Specification<SubscriptionRoot>,
    ) -> Result<Option<SubscriptionRoot>, Failure<PersistenceUnavailable>>;
}
