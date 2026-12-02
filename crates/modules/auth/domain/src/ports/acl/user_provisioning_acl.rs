use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

/// The user module already holds a user under this email.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("UserProvisioningConflict: {email}")]
pub struct UserProvisioningConflict {
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProvisionError {
    #[error(transparent)]
    UserProvisioningConflict(UserProvisioningConflict),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

/// Sign-in's view of the user module: provision a user known only by email, or find the one
/// already registered under it.
#[async_trait]
pub trait UserProvisioning: Send + Sync + 'static {
    async fn provision(&self, email: &str) -> Result<UserId, Failure<ProvisionError>>;

    async fn find_by_email(
        &self,
        email: &str,
    ) -> Result<Option<UserId>, Failure<PersistenceUnavailable>>;
}
