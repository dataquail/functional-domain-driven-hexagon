use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use organization_domain::invitation::errors::{
    InvitationAlreadyAccepted, InvitationExpired, InvitationNotAcceptable, InvitationRevoked,
    InvitationTokenNotFound,
};
use organization_domain::organization::errors::SuperAdminCannotOwnOrganization;
use serde::{Deserialize, Serialize};

/// Accepts an invitation by its token, making the caller a member of the organization that issued it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptInvitationCommand {
    pub token: String,
    pub user_id: UserId,
}

/// The organization the caller joined, on the wire as the bare id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AcceptedOrganizationId(pub OrganizationId);

impl Message for AcceptInvitationCommand {
    type Side = Write;
    const TAG: &'static str = "AcceptInvitationCommand";
    type Success = AcceptedOrganizationId;
    type Failure = AcceptInvitationError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum AcceptInvitationError {
    #[error(transparent)]
    InvitationTokenNotFound(InvitationTokenNotFound),
    #[error(transparent)]
    InvitationAlreadyAccepted(InvitationAlreadyAccepted),
    #[error(transparent)]
    InvitationRevoked(InvitationRevoked),
    #[error(transparent)]
    InvitationExpired(InvitationExpired),
    #[error(transparent)]
    SuperAdminCannotOwnOrganization(SuperAdminCannotOwnOrganization),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<InvitationTokenNotFound> for AcceptInvitationError {
    fn from(error: InvitationTokenNotFound) -> Self {
        Self::InvitationTokenNotFound(error)
    }
}

impl From<InvitationAlreadyAccepted> for AcceptInvitationError {
    fn from(error: InvitationAlreadyAccepted) -> Self {
        Self::InvitationAlreadyAccepted(error)
    }
}

impl From<InvitationRevoked> for AcceptInvitationError {
    fn from(error: InvitationRevoked) -> Self {
        Self::InvitationRevoked(error)
    }
}

impl From<InvitationExpired> for AcceptInvitationError {
    fn from(error: InvitationExpired) -> Self {
        Self::InvitationExpired(error)
    }
}

impl From<SuperAdminCannotOwnOrganization> for AcceptInvitationError {
    fn from(error: SuperAdminCannotOwnOrganization) -> Self {
        Self::SuperAdminCannotOwnOrganization(error)
    }
}

impl From<PersistenceUnavailable> for AcceptInvitationError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

impl From<InvitationNotAcceptable> for AcceptInvitationError {
    fn from(error: InvitationNotAcceptable) -> Self {
        match error {
            InvitationNotAcceptable::AlreadyAccepted(inner) => {
                Self::InvitationAlreadyAccepted(inner)
            }
            InvitationNotAcceptable::Revoked(inner) => Self::InvitationRevoked(inner),
            InvitationNotAcceptable::Expired(inner) => Self::InvitationExpired(inner),
        }
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{InvitationId, OrganizationId, PersistenceUnavailable, UserId};
    use organization_domain::invitation::errors::{
        InvitationAlreadyAccepted, InvitationExpired, InvitationRevoked, InvitationTokenNotFound,
    };
    use organization_domain::organization::errors::SuperAdminCannotOwnOrganization;
    use uuid::Uuid;

    use super::{AcceptInvitationCommand, AcceptInvitationError, AcceptedOrganizationId};

    const INVITATION: InvitationId = InvitationId::new(Uuid::from_u128(3));
    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));
    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for AcceptInvitationCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                token: "tok-abc".to_owned(),
                user_id: USER,
            }]
        }
    }

    impl Sample for AcceptedOrganizationId {
        fn samples() -> Vec<Self> {
            vec![Self(ORGANIZATION)]
        }
    }

    impl Sample for AcceptInvitationError {
        fn samples() -> Vec<Self> {
            vec![
                InvitationTokenNotFound {}.into(),
                InvitationAlreadyAccepted {
                    invitation_id: INVITATION,
                }
                .into(),
                InvitationRevoked {
                    invitation_id: INVITATION,
                }
                .into(),
                InvitationExpired {
                    invitation_id: INVITATION,
                }
                .into(),
                SuperAdminCannotOwnOrganization { user_id: USER }.into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
