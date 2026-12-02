use cqrs::testing::RecordingEventBus;
use kernel::ddd::{OrganizationId, Spec, UserId};
use organization_domain::membership::errors::MembershipNotFound;
use organization_domain::membership::events::MembershipRevoked;
use organization_domain::membership::root_ops::{CreateInput, create};
use organization_domain::membership::specification::{for_organization, for_user};
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use organization_infrastructure::repositories::membership::repository_fake::MembershipRepositoryFake;
use pretty_assertions::assert_eq;
use time::macros::datetime;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{RemoveMemberCommand, RemoveMemberError};
use super::handler::remove_member_handler;

const MEMBER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ACTOR: UserId = UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));

struct Harness {
    memberships: MembershipRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new() -> Self {
        Self {
            memberships: MembershipRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn run(&self) -> Result<(), RemoveMemberError> {
        remove_member_handler(
            &self.memberships,
            &self.events.bus(),
            &self.unit_of_work,
            RemoveMemberCommand {
                target_user_id: MEMBER,
                organization_id: ORG,
                actor_user_id: ACTOR,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn deletes_the_membership_and_publishes_membership_revoked() {
    let harness = Harness::new();
    let membership = create(CreateInput {
        user_id: MEMBER,
        organization_id: ORG,
        now: datetime!(2026-01-01 00:00 UTC),
    })
    .membership;
    harness.memberships.insert_one(&membership).await.unwrap();

    harness.run().await.unwrap();

    assert_eq!(
        harness
            .memberships
            .find_one(&Spec::and([for_user(MEMBER), for_organization(ORG)]))
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        harness.events.of_type::<MembershipRevoked>(),
        vec![MembershipRevoked {
            user_id: MEMBER,
            organization_id: ORG
        }]
    );
}

#[tokio::test]
async fn fails_membership_not_found_when_the_user_isnt_a_member() {
    let harness = Harness::new();

    assert_eq!(
        harness.run().await,
        Err(MembershipNotFound {
            user_id: MEMBER,
            organization_id: ORG
        }
        .into())
    );
}
