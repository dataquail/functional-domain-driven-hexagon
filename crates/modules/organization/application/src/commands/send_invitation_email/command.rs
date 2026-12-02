use cqrs::{Message, Write};
use kernel::ddd::{InvitationId, PersistenceUnavailable};
use organization_domain::invitation::errors::InvitationEmailUndelivered;
use serde::{Deserialize, Serialize};

/// Mails an invitation's current link to its invitee. Runs after the issuing transaction commits, so an invitation gone since is nothing to send.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendInvitationEmailCommand {
    pub invitation_id: InvitationId,
}

impl Message for SendInvitationEmailCommand {
    type Side = Write;
    const TAG: &'static str = "SendInvitationEmailCommand";
    type Success = ();
    type Failure = SendInvitationEmailError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum SendInvitationEmailError {
    #[error(transparent)]
    InvitationEmailUndelivered(InvitationEmailUndelivered),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<InvitationEmailUndelivered> for SendInvitationEmailError {
    fn from(error: InvitationEmailUndelivered) -> Self {
        Self::InvitationEmailUndelivered(error)
    }
}

impl From<PersistenceUnavailable> for SendInvitationEmailError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{InvitationId, PersistenceUnavailable};
    use organization_domain::invitation::errors::InvitationEmailUndelivered;
    use uuid::Uuid;

    use super::{SendInvitationEmailCommand, SendInvitationEmailError};

    const INVITATION: InvitationId = InvitationId::new(Uuid::from_u128(3));

    impl Sample for SendInvitationEmailCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                invitation_id: INVITATION,
            }]
        }
    }

    impl Sample for SendInvitationEmailError {
        fn samples() -> Vec<Self> {
            vec![
                InvitationEmailUndelivered {
                    message: "relay down".to_owned(),
                }
                .into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
