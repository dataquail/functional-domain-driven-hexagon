use cqrs::{Message, Read};
use kernel::ddd::{InvitationId, OrganizationId, PersistenceUnavailable};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// An organization's open invitations — neither accepted nor revoked — newest first. An open
/// invitation past its expiry is listed as `expired`, so an admin can resend it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindPendingInvitationsQuery {
    pub organization_id: OrganizationId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PendingInvitationStatus {
    Pending,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingInvitationView {
    pub invitation_id: InvitationId,
    pub invitee_email: String,
    pub status: PendingInvitationStatus,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

impl Message for FindPendingInvitationsQuery {
    type Side = Read;
    const TAG: &'static str = "FindPendingInvitationsQuery";
    type Success = Vec<PendingInvitationView>;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{InvitationId, OrganizationId};
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::{FindPendingInvitationsQuery, PendingInvitationStatus, PendingInvitationView};

    impl Sample for FindPendingInvitationsQuery {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: OrganizationId::new(Uuid::from_u128(1)),
            }]
        }
    }

    impl Sample for PendingInvitationView {
        fn samples() -> Vec<Self> {
            let invitation = |status| Self {
                invitation_id: InvitationId::new(Uuid::from_u128(2)),
                invitee_email: "alice@example.com".to_owned(),
                status,
                expires_at: OffsetDateTime::UNIX_EPOCH,
                created_at: OffsetDateTime::UNIX_EPOCH,
            };
            vec![
                invitation(PendingInvitationStatus::Pending),
                invitation(PendingInvitationStatus::Expired),
            ]
        }
    }
}
