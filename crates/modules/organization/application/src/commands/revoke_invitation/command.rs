use cqrs::{Message, Write};
use kernel::ddd::{InvitationId, PersistenceUnavailable, UserId};
use organization_domain::invitation::errors::{
    InvitationAlreadyAccepted, InvitationAlreadyRevoked, InvitationMissingError,
    InvitationNotFound, InvitationNotOpen,
};
use serde::{Deserialize, Serialize};

/// Revokes an open invitation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokeInvitationCommand {
    pub invitation_id: InvitationId,
    pub actor_user_id: UserId,
}

impl Message for RevokeInvitationCommand {
    type Side = Write;
    const TAG: &'static str = "RevokeInvitationCommand";
    type Success = ();
    type Failure = RevokeInvitationError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum RevokeInvitationError {
    #[error(transparent)]
    InvitationNotFound(InvitationNotFound),
    #[error(transparent)]
    InvitationAlreadyAccepted(InvitationAlreadyAccepted),
    #[error(transparent)]
    InvitationAlreadyRevoked(InvitationAlreadyRevoked),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<InvitationNotFound> for RevokeInvitationError {
    fn from(error: InvitationNotFound) -> Self {
        Self::InvitationNotFound(error)
    }
}

impl From<InvitationAlreadyAccepted> for RevokeInvitationError {
    fn from(error: InvitationAlreadyAccepted) -> Self {
        Self::InvitationAlreadyAccepted(error)
    }
}

impl From<InvitationAlreadyRevoked> for RevokeInvitationError {
    fn from(error: InvitationAlreadyRevoked) -> Self {
        Self::InvitationAlreadyRevoked(error)
    }
}

impl From<PersistenceUnavailable> for RevokeInvitationError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

impl From<InvitationNotOpen> for RevokeInvitationError {
    fn from(error: InvitationNotOpen) -> Self {
        match error {
            InvitationNotOpen::AlreadyAccepted(inner) => Self::InvitationAlreadyAccepted(inner),
            InvitationNotOpen::AlreadyRevoked(inner) => Self::InvitationAlreadyRevoked(inner),
        }
    }
}

impl From<InvitationMissingError> for RevokeInvitationError {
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

    use super::{RevokeInvitationCommand, RevokeInvitationError};

    const INVITATION: InvitationId = InvitationId::new(Uuid::from_u128(3));
    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for RevokeInvitationCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                invitation_id: INVITATION,
                actor_user_id: USER,
            }]
        }
    }

    impl Sample for RevokeInvitationError {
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
