use cqrs::testing::RecordingEventBus;
use kernel::ddd::{OrganizationId, Spec, UserId};
use organization_domain::organization_roles::errors::{
    AlreadyHasOrganizationRole, CannotPromoteSelfInOrganization,
};
use organization_domain::organization_roles::events::OrganizationRoleGranted;
use organization_domain::organization_roles::issued_role_value_object::IssuedRoleValueObject;
use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject::Admin;
use organization_domain::organization_roles::specification::{for_organization, for_user};
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use organization_infrastructure::repositories::organization_roles::repository_fake::OrganizationRolesRepositoryFake;
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{GrantOrganizationRoleCommand, GrantOrganizationRoleError};
use super::handler::grant_organization_role_handler;

const MEMBER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ACTOR: UserId = UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));

struct Harness {
    organization_roles: OrganizationRolesRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new() -> Self {
        Self {
            organization_roles: OrganizationRolesRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn grant(
        &self,
        user_id: UserId,
        actor_user_id: UserId,
    ) -> Result<(), GrantOrganizationRoleError> {
        grant_organization_role_handler(
            &self.organization_roles,
            &self.events.bus(),
            &self.unit_of_work,
            GrantOrganizationRoleCommand {
                user_id,
                organization_id: ORG,
                role: Admin,
                actor_user_id,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn persists_the_role_and_publishes_organization_role_granted_with_issued_by() {
    let harness = Harness::new();

    harness.grant(MEMBER, ACTOR).await.unwrap();

    let stored = harness
        .organization_roles
        .find_one(&Spec::and([for_user(MEMBER), for_organization(ORG)]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        stored.roles,
        vec![IssuedRoleValueObject {
            role: Admin,
            issued_by: ACTOR
        }]
    );
    assert_eq!(
        harness.events.of_type::<OrganizationRoleGranted>(),
        vec![OrganizationRoleGranted {
            user_id: MEMBER,
            organization_id: ORG,
            role: Admin,
            issued_by: ACTOR
        }]
    );
}

#[tokio::test]
async fn fails_cannot_promote_self_in_organization_when_actor_equals_target() {
    let harness = Harness::new();

    assert_eq!(
        harness.grant(ACTOR, ACTOR).await,
        Err(CannotPromoteSelfInOrganization {
            user_id: ACTOR,
            organization_id: ORG
        }
        .into())
    );
}

#[tokio::test]
async fn fails_already_has_organization_role_when_the_role_is_already_granted() {
    let harness = Harness::new();
    harness.grant(MEMBER, ACTOR).await.unwrap();

    assert_eq!(
        harness.grant(MEMBER, ACTOR).await,
        Err(AlreadyHasOrganizationRole {
            user_id: MEMBER,
            organization_id: ORG,
            role: Admin
        }
        .into())
    );
}
