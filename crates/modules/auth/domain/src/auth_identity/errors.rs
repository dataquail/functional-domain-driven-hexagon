use serde::{Deserialize, Serialize};

/// An unknown subject whose id_token carries no email to provision a user with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("IdentityMissingEmail: {subject}")]
pub struct IdentityMissingEmail {
    pub subject: String,
}

impl IdentityMissingEmail {
    pub const TAG: &'static str = "IdentityMissingEmail";
}

/// The email already belongs to a user this identity may not claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("IdentityEmailAlreadyRegistered: {email}")]
pub struct IdentityEmailAlreadyRegistered {
    pub email: String,
}

impl IdentityEmailAlreadyRegistered {
    pub const TAG: &'static str = "IdentityEmailAlreadyRegistered";
}
