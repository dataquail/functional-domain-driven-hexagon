use cqrs::testing::RecordingEventBus;
use kernel::ddd::{InvitationId, OrganizationId, UserId};
use kernel::testing::{CryptoFake, FixedClock};
use organization_domain::invitation::errors::{
    InvitationAlreadyAccepted, InvitationAlreadyRevoked,
};
use organization_domain::invitation::events::InvitationReissued;
use organization_domain::invitation::root::InvitationRoot;
use organization_domain::invitation::root_ops::{AcceptInput, IssueInput, accept, issue, revoke};
use organization_domain::invitation::specification::with_id;
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use organization_infrastructure::repositories::invitation::repository_fake::InvitationRepositoryFake;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{ResendInvitationCommand, ResendInvitationError};
use super::handler::resend_invitation_handler;

const INVITATION: InvitationId =
    InvitationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ACTOR: UserId = UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const ISSUED_AT: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);
const ORIGINAL_EXPIRY: OffsetDateTime = datetime!(2026-01-08 00:00 UTC);
const CLOCK_NOW: OffsetDateTime = datetime!(2026-01-05 00:00 UTC);

fn seed() -> InvitationRoot {
    issue(IssueInput {
        id: INVITATION,
        organization_id: ORG,
        invitee_email: "alice@example.com".to_owned(),
        token: "tok-original".to_owned(),
        expires_at: ORIGINAL_EXPIRY,
        now: ISSUED_AT,
    })
    .invitation
}

struct Harness {
    invitations: InvitationRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    async fn with(invitation: InvitationRoot) -> Self {
        let harness = Self {
            invitations: InvitationRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        };
        harness.invitations.insert_one(&invitation).await.unwrap();
        harness
    }

    async fn resend(&self) -> Result<(), ResendInvitationError> {
        resend_invitation_handler(
            &self.invitations,
            &self.events.bus(),
            &self.unit_of_work,
            &FixedClock::at(CLOCK_NOW),
            &CryptoFake::new(),
            ResendInvitationCommand {
                invitation_id: INVITATION,
                ttl_seconds: 60 * 60 * 24 * 7,
                actor_user_id: ACTOR,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn rotates_the_token_resets_expiry_and_emits_invitation_reissued() {
    let harness = Harness::with(seed()).await;

    harness.resend().await.unwrap();

    let stored = harness
        .invitations
        .find_one(&with_id(INVITATION))
        .await
        .unwrap()
        .unwrap();
    assert_ne!(stored.token, "tok-original");
    assert!(stored.expires_at > ORIGINAL_EXPIRY);
    assert_eq!((stored.accepted_at, stored.revoked_at), (None, None));
    assert_eq!(harness.events.of_type::<InvitationReissued>().len(), 1);
}

#[tokio::test]
async fn fails_invitation_already_revoked_when_the_invitation_was_revoked() {
    let harness = Harness::with(revoke(&seed(), ISSUED_AT).unwrap().invitation).await;

    assert_eq!(
        harness.resend().await,
        Err(InvitationAlreadyRevoked {
            invitation_id: INVITATION
        }
        .into())
    );
}

#[tokio::test]
async fn fails_invitation_already_accepted_when_the_invitation_was_accepted() {
    let accepted = accept(
        &seed(),
        &AcceptInput {
            user_id: ACTOR,
            now: ISSUED_AT,
        },
    )
    .unwrap();
    let harness = Harness::with(accepted.invitation).await;

    assert_eq!(
        harness.resend().await,
        Err(InvitationAlreadyAccepted {
            invitation_id: INVITATION
        }
        .into())
    );
}
