use kernel::ddd::{InvitationId, PersistenceUnavailable};
use serde::{Deserialize, Serialize};

macro_rules! invitation_error {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
        #[serde(rename_all = "camelCase")]
        #[error("{}: {invitation_id}", Self::TAG)]
        pub struct $name {
            pub invitation_id: InvitationId,
        }

        impl $name {
            pub const TAG: &'static str = stringify!($name);
        }
    };
}

invitation_error!(InvitationNotFound);
invitation_error!(InvitationExpired);
invitation_error!(InvitationAlreadyAccepted);
invitation_error!(
    /// A second revoke fails rather than passing silently, like a second soft-delete.
    InvitationAlreadyRevoked
);
invitation_error!(
    /// What `accept` answers for a revoked invitation.
    InvitationRevoked
);

/// A lookup by token found nothing. It carries no token, so the secret never reaches a span or log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("InvitationTokenNotFound")]
pub struct InvitationTokenNotFound {}

impl InvitationTokenNotFound {
    pub const TAG: &'static str = "InvitationTokenNotFound";
}

/// The mail transport refused the invitation email; the reaction fails so delivery is retried.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("InvitationEmailUndelivered: {message}")]
pub struct InvitationEmailUndelivered {
    pub message: String,
}

impl InvitationEmailUndelivered {
    pub const TAG: &'static str = "InvitationEmailUndelivered";
}

/// Why `accept` refuses.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvitationNotAcceptable {
    #[error(transparent)]
    AlreadyAccepted(InvitationAlreadyAccepted),
    #[error(transparent)]
    Revoked(InvitationRevoked),
    #[error(transparent)]
    Expired(InvitationExpired),
}

/// Why `revoke` and `reissue` refuse: the invitation is no longer open.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvitationNotOpen {
    #[error(transparent)]
    AlreadyAccepted(InvitationAlreadyAccepted),
    #[error(transparent)]
    AlreadyRevoked(InvitationAlreadyRevoked),
}

/// What `update_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvitationMissingError {
    #[error(transparent)]
    InvitationNotFound(InvitationNotFound),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<InvitationNotFound> for InvitationMissingError {
    fn from(error: InvitationNotFound) -> Self {
        Self::InvitationNotFound(error)
    }
}

impl From<PersistenceUnavailable> for InvitationMissingError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}
