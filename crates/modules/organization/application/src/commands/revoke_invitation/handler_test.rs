use cqrs::testing::RecordingEventBus;
use kernel::ddd::{InvitationId, OrganizationId, UserId};
use kernel::testing::FixedClock;
use organization_domain::invitation::errors::{
    InvitationAlreadyAccepted, InvitationAlreadyRevoked, InvitationNotFound,
};
use organization_domain::invitation::events::InvitationRevoked;
use organization_domain::invitation::root::InvitationRoot;
use organization_domain::invitation::root_ops::{AcceptInput, IssueInput, accept, issue};
use organization_domain::invitation::specification::with_id;
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use organization_infrastructure::repositories::invitation::repository_fake::InvitationRepositoryFake;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{RevokeInvitationCommand, RevokeInvitationError};
use super::handler::revoke_invitation_handler;

const INVITATION: InvitationId =
    InvitationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ACTOR: UserId = UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);

fn seed() -> InvitationRoot {
    issue(IssueInput {
        id: INVITATION,
        organization_id: ORG,
        invitee_email: "alice@example.com".to_owned(),
        token: "tok-abc".to_owned(),
        expires_at: datetime!(2026-01-08 00:00 UTC),
        now: NOW,
    })
    .invitation
}

struct Harness {
    invitations: InvitationRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new() -> Self {
        Self {
            invitations: InvitationRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn revoke(&self) -> Result<(), RevokeInvitationError> {
        revoke_invitation_handler(
            &self.invitations,
            &self.events.bus(),
            &self.unit_of_work,
            &FixedClock::at(NOW),
            RevokeInvitationCommand {
                invitation_id: INVITATION,
                actor_user_id: ACTOR,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn marks_invitation_revoked_and_publishes_invitation_revoked() {
    let harness = Harness::new();
    harness.invitations.insert_one(&seed()).await.unwrap();

    harness.revoke().await.unwrap();

    let stored = harness
        .invitations
        .find_one(&with_id(INVITATION))
        .await
        .unwrap()
        .unwrap();
    assert!(stored.revoked_at.is_some());
    assert_eq!(
        harness.events.of_type::<InvitationRevoked>(),
        vec![InvitationRevoked {
            invitation_id: INVITATION,
            organization_id: ORG
        }]
    );
}

#[tokio::test]
async fn fails_invitation_not_found_when_the_id_is_unknown() {
    let harness = Harness::new();

    assert_eq!(
        harness.revoke().await,
        Err(InvitationNotFound {
            invitation_id: INVITATION
        }
        .into())
    );
}

#[tokio::test]
async fn fails_invitation_already_accepted_when_the_invitation_was_accepted() {
    let harness = Harness::new();
    let accepted = accept(
        &seed(),
        &AcceptInput {
            user_id: ACTOR,
            now: NOW,
        },
    )
    .unwrap();
    harness
        .invitations
        .insert_one(&accepted.invitation)
        .await
        .unwrap();

    assert_eq!(
        harness.revoke().await,
        Err(InvitationAlreadyAccepted {
            invitation_id: INVITATION
        }
        .into())
    );
}

#[tokio::test]
async fn fails_invitation_already_revoked_on_a_second_revoke() {
    let harness = Harness::new();
    harness.invitations.insert_one(&seed()).await.unwrap();
    harness.revoke().await.unwrap();

    assert_eq!(
        harness.revoke().await,
        Err(InvitationAlreadyRevoked {
            invitation_id: INVITATION
        }
        .into())
    );
}
