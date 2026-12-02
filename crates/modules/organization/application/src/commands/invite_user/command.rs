use cqrs::{Message, Write};
use kernel::ddd::{InvitationId, OrganizationId, PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

/// Invites an email address to an organization. An open invitation for the same address is reissued rather than duplicated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteUserCommand {
    pub organization_id: OrganizationId,
    pub invitee_email: String,
    pub ttl_seconds: i64,
    pub actor_user_id: UserId,
}

/// The invitation issued or reissued, on the wire as the bare id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct InvitedInvitationId(pub InvitationId);

impl Message for InviteUserCommand {
    type Side = Write;
    const TAG: &'static str = "InviteUserCommand";
    type Success = InvitedInvitationId;
    type Failure = PersistenceUnavailable;
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{InvitationId, OrganizationId, UserId};
    use uuid::Uuid;

    use super::{InviteUserCommand, InvitedInvitationId};

    const INVITATION: InvitationId = InvitationId::new(Uuid::from_u128(3));
    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));
    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for InviteUserCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: ORGANIZATION,
                invitee_email: "alice@example.com".to_owned(),
                ttl_seconds: 604_800,
                actor_user_id: USER,
            }]
        }
    }

    impl Sample for InvitedInvitationId {
        fn samples() -> Vec<Self> {
            vec![Self(INVITATION)]
        }
    }
}
