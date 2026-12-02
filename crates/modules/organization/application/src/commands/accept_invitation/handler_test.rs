use cqrs::testing::RecordingEventBus;
use kernel::ddd::{InvitationId, OrganizationId, Spec, UserId};
use kernel::testing::FixedClock;
use organization_domain::invitation::errors::{
    InvitationAlreadyAccepted, InvitationExpired, InvitationRevoked, InvitationTokenNotFound,
};
use organization_domain::invitation::events::InvitationAccepted;
use organization_domain::invitation::root::InvitationRoot;
use organization_domain::invitation::root_ops::{AcceptInput, IssueInput, accept, issue, revoke};
use organization_domain::invitation::specification::with_id;
use organization_domain::membership::events::MembershipCreated;
use organization_domain::membership::specification::{for_organization, for_user};
use organization_domain::organization::errors::SuperAdminCannotOwnOrganization;
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use organization_infrastructure::acl::platform_roles::acl_fake::PlatformRolesFake;
use organization_infrastructure::repositories::invitation::repository_fake::InvitationRepositoryFake;
use organization_infrastructure::repositories::membership::repository_fake::MembershipRepositoryFake;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{AcceptInvitationCommand, AcceptInvitationError, AcceptedOrganizationId};
use super::handler::accept_invitation_handler;

const INVITATION: InvitationId =
    InvitationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const USER: UserId = UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const SUPER_ADMIN: UserId = UserId::new(Uuid::from_u128(0x5555_5555_5555_5555_5555_5555_5555_5555));
const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);
const IN_ONE_WEEK: OffsetDateTime = datetime!(2026-01-08 00:00 UTC);

fn seed() -> InvitationRoot {
    issue(IssueInput {
        id: INVITATION,
        organization_id: ORG,
        invitee_email: "alice@example.com".to_owned(),
        token: "tok-abc".to_owned(),
        expires_at: IN_ONE_WEEK,
        now: NOW,
    })
    .invitation
}

struct Harness {
    platform_roles: PlatformRolesFake,
    invitations: InvitationRepositoryFake,
    memberships: MembershipRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
    clock: FixedClock,
}

impl Harness {
    fn new() -> Self {
        Self {
            platform_roles: PlatformRolesFake::with_super_admins([SUPER_ADMIN]),
            invitations: InvitationRepositoryFake::new(),
            memberships: MembershipRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
            clock: FixedClock::at(NOW),
        }
    }

    async fn accept(
        &self,
        token: &str,
        user_id: UserId,
    ) -> Result<OrganizationId, AcceptInvitationError> {
        accept_invitation_handler(
            &self.platform_roles,
            &self.invitations,
            &self.memberships,
            &self.events.bus(),
            &self.unit_of_work,
            &self.clock,
            AcceptInvitationCommand {
                token: token.to_owned(),
                user_id,
            },
        )
        .await
        .map(|AcceptedOrganizationId(id)| id)
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn creates_the_membership_marks_invitation_accepted_dispatches_both_events() {
    let harness = Harness::new();
    harness.invitations.insert_one(&seed()).await.unwrap();

    assert_eq!(harness.accept("tok-abc", USER).await, Ok(ORG));

    let updated = harness
        .invitations
        .find_one(&with_id(INVITATION))
        .await
        .unwrap()
        .unwrap();
    assert!(updated.accepted_at.is_some());
    let membership = harness
        .memberships
        .find_one(&Spec::and([for_user(USER), for_organization(ORG)]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(membership.user_id, USER);
    assert_eq!(harness.events.of_type::<InvitationAccepted>().len(), 1);
    assert_eq!(
        harness.events.of_type::<MembershipCreated>(),
        vec![MembershipCreated {
            user_id: USER,
            organization_id: ORG
        }]
    );
}

#[tokio::test]
async fn fails_invitation_token_not_found_when_no_invitation_matches_the_token() {
    let harness = Harness::new();

    assert_eq!(
        harness.accept("missing", USER).await,
        Err(InvitationTokenNotFound {}.into())
    );
}

#[tokio::test]
async fn fails_invitation_already_accepted_on_a_second_accept() {
    let harness = Harness::new();
    let accepted = accept(
        &seed(),
        &AcceptInput {
            user_id: USER,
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
        harness.accept("tok-abc", USER).await,
        Err(InvitationAlreadyAccepted {
            invitation_id: INVITATION
        }
        .into())
    );
}

#[tokio::test]
async fn fails_invitation_revoked_when_the_invitation_was_revoked() {
    let harness = Harness::new();
    let revoked = revoke(&seed(), NOW).unwrap();
    harness
        .invitations
        .insert_one(&revoked.invitation)
        .await
        .unwrap();

    assert_eq!(
        harness.accept("tok-abc", USER).await,
        Err(InvitationRevoked {
            invitation_id: INVITATION
        }
        .into())
    );
}

#[tokio::test]
async fn fails_invitation_expired_when_the_invitation_has_expired() {
    let harness = Harness::new();
    let expired = issue(IssueInput {
        id: INVITATION,
        organization_id: ORG,
        invitee_email: "alice@example.com".to_owned(),
        token: "tok-abc".to_owned(),
        expires_at: datetime!(2020-01-01 00:00 UTC),
        now: datetime!(2019-12-01 00:00 UTC),
    })
    .invitation;
    harness.invitations.insert_one(&expired).await.unwrap();

    assert_eq!(
        harness.accept("tok-abc", USER).await,
        Err(InvitationExpired {
            invitation_id: INVITATION
        }
        .into())
    );
}

#[tokio::test]
async fn rejects_with_super_admin_cannot_own_organization_when_caller_is_a_super_admin() {
    let harness = Harness::new();
    harness.invitations.insert_one(&seed()).await.unwrap();

    assert_eq!(
        harness.accept("tok-abc", SUPER_ADMIN).await,
        Err(SuperAdminCannotOwnOrganization {
            user_id: SUPER_ADMIN
        }
        .into())
    );
}
