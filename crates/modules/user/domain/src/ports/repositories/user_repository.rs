use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification, UserId};

use crate::user::errors::{InsertUserError, UserMissingError};
use crate::user::root::UserRoot;

/// Insert, update and delete the aggregate, and read it back by a specification. Absence is
/// `None`; turning it into `UserNotFound` is the caller's job.
#[async_trait]
pub trait UserRepository: Send + Sync + 'static {
    async fn insert_one(&self, user: &UserRoot) -> Result<(), Failure<InsertUserError>>;

    async fn update_one(&self, user: &UserRoot) -> Result<(), Failure<UserMissingError>>;

    async fn delete_one(&self, id: UserId) -> Result<(), Failure<UserMissingError>>;

    async fn find_one(
        &self,
        spec: &Specification<UserRoot>,
    ) -> Result<Option<UserRoot>, Failure<PersistenceUnavailable>>;
}
