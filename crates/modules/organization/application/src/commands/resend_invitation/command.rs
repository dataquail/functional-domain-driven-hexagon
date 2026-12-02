use cqrs::{Message, Write};
use kernel::ddd::{InvitationId, PersistenceUnavailable, UserId};
use organization_domain::invitation::errors::{
    InvitationAlreadyAccepted, InvitationAlreadyRevoked, InvitationMissingError,
    InvitationNotFound, InvitationNotOpen,
};
use serde::{Deserialize, Serialize};

/// Rotates an open invitation's token and resets its expiry, so the previous link stops working.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResendInvitationCommand {
    pub invitation_id: InvitationId,
    pub ttl_seconds: i64,
    pub actor_user_id: UserId,
}

impl Message for ResendInvitationCommand {
    type Side = Write;
    const TAG: &'static str = "ResendInvitationCommand";
    type Success = ();
    type Failure = ResendInvitationError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum ResendInvitationError {
    #[error(transparent)]
    InvitationNotFound(InvitationNotFound),
    #[error(transparent)]
    InvitationAlreadyAccepted(InvitationAlreadyAccepted),
    #[error(transparent)]
    InvitationAlreadyRevoked(InvitationAlreadyRevoked),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<InvitationNotFound> for ResendInvitationError {
    fn from(error: InvitationNotFound) -> Self {
        Self::InvitationNotFound(error)
    }
}

impl From<InvitationAlreadyAccepted> for ResendInvitationError {
    fn from(error: InvitationAlreadyAccepted) -> Self {
        Self::InvitationAlreadyAccepted(error)
    }
}

impl From<InvitationAlreadyRevoked> for ResendInvitationError {
    fn from(error: InvitationAlreadyRevoked) -> Self {
        Self::InvitationAlreadyRevoked(error)
    }
}

impl From<PersistenceUnavailable> for ResendInvitationError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

impl From<InvitationNotOpen> for ResendInvitationError {
    fn from(error: InvitationNotOpen) -> Self {
        match error {
            InvitationNotOpen::AlreadyAccepted(inner) => Self::InvitationAlreadyAccepted(inner),
            InvitationNotOpen::AlreadyRevoked(inner) => Self::InvitationAlreadyRevoked(inner),
        }
    }
}

impl From<InvitationMissingError> for ResendInvitationError {
    fn from(error: InvitationMissingError) -> Self {
        match error {
            InvitationMissingError::InvitationNotFound(inner) => Self::InvitationNotFound(inner),
            InvitationMissingError::PersistenceUnavailable(inner) => {
                Self::PersistenceUnavailable(inner)
            }
        }
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{InvitationId, PersistenceUnavailable, UserId};
    use organization_domain::invitation::errors::{
        InvitationAlreadyAccepted, InvitationAlreadyRevoked, InvitationNotFound,
    };
    use uuid::Uuid;

    use super::{ResendInvitationCommand, ResendInvitationError};

    const INVITATION: InvitationId = InvitationId::new(Uuid::from_u128(3));
    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for ResendInvitationCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                invitation_id: INVITATION,
                ttl_seconds: 604_800,
                actor_user_id: USER,
            }]
        }
    }

    impl Sample for ResendInvitationError {
        fn samples() -> Vec<Self> {
            vec![
                InvitationNotFound {
                    invitation_id: INVITATION,
                }
                .into(),
                InvitationAlreadyAccepted {
                    invitation_id: INVITATION,
                }
                .into(),
                InvitationAlreadyRevoked {
                    invitation_id: INVITATION,
                }
                .into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
