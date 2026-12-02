use cqrs::testing::RecordingEventBus;
use kernel::ddd::{InvitationId, OrganizationId, UserId};
use kernel::testing::{CryptoFake, FixedClock};
use organization_domain::invitation::events::{InvitationIssued, InvitationReissued};
use organization_domain::invitation::specification::{for_organization, with_id};
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use organization_infrastructure::repositories::invitation::repository_fake::InvitationRepositoryFake;
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{InviteUserCommand, InvitedInvitationId};
use super::handler::invite_user_handler;

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ACTOR: UserId = UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const ONE_WEEK: i64 = 60 * 60 * 24 * 7;

struct Harness {
    invitations: InvitationRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
    clock: FixedClock,
    crypto: CryptoFake,
}

impl Harness {
    fn new() -> Self {
        Self {
            invitations: InvitationRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
            clock: FixedClock::new(),
            crypto: CryptoFake::new(),
        }
    }

    async fn invite(&self) -> InvitationId {
        let InvitedInvitationId(id) = invite_user_handler(
            &self.invitations,
            &self.events.bus(),
            &self.unit_of_work,
            &self.clock,
            &self.crypto,
            InviteUserCommand {
                organization_id: ORG,
                invitee_email: "alice@example.com".to_owned(),
                ttl_seconds: ONE_WEEK,
                actor_user_id: ACTOR,
            },
        )
        .await
        .unwrap();
        id
    }
}

#[tokio::test]
async fn inserts_an_invitation_and_publishes_invitation_issued() {
    let harness = Harness::new();

    let id = harness.invite().await;

    let stored = harness
        .invitations
        .find_one(&with_id(id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (stored.organization_id, stored.invitee_email.as_str()),
        (ORG, "alice@example.com")
    );
    assert!(!stored.token.is_empty());
    assert_eq!(
        harness.events.of_type::<InvitationIssued>(),
        vec![InvitationIssued {
            invitation_id: id,
            organization_id: ORG,
            invitee_email: "alice@example.com".to_owned()
        }]
    );
}

#[tokio::test]
async fn inviting_an_email_with_an_open_invite_reissues_it_instead_of_duplicating() {
    let harness = Harness::new();
    let first_id = harness.invite().await;
    let first_token = harness
        .invitations
        .find_one(&with_id(first_id))
        .await
        .unwrap()
        .unwrap()
        .token;

    let second_id = harness.invite().await;

    assert_eq!(second_id, first_id);
    let all = harness
        .invitations
        .find_many(&for_organization(ORG))
        .await
        .unwrap();
    assert_eq!(all.len(), 1);
    assert_ne!(all[0].token, first_token);
    assert_eq!(harness.events.of_type::<InvitationIssued>().len(), 1);
    assert_eq!(harness.events.of_type::<InvitationReissued>().len(), 1);
}
