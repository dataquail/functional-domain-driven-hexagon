use cqrs::testing::RecordingEventBus;
use kernel::ddd::{OrganizationId, Spec, UserId};
use organization_domain::organization_roles::errors::DoesNotHaveOrganizationRole;
use organization_domain::organization_roles::events::OrganizationRoleRevoked;
use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject::Admin;
use organization_domain::organization_roles::root_ops::{empty, grant_role};
use organization_domain::organization_roles::specification::{for_organization, for_user};
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use organization_infrastructure::repositories::organization_roles::repository_fake::OrganizationRolesRepositoryFake;
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{RevokeOrganizationRoleCommand, RevokeOrganizationRoleError};
use super::handler::revoke_organization_role_handler;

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

    async fn revoke(&self) -> Result<(), RevokeOrganizationRoleError> {
        revoke_organization_role_handler(
            &self.organization_roles,
            &self.events.bus(),
            &self.unit_of_work,
            RevokeOrganizationRoleCommand {
                user_id: MEMBER,
                organization_id: ORG,
                role: Admin,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn removes_the_role_and_publishes_organization_role_revoked() {
    let harness = Harness::new();
    let granted = grant_role(&empty(MEMBER, ORG), Admin, ACTOR).unwrap();
    harness
        .organization_roles
        .upsert_one(&granted.organization_roles)
        .await
        .unwrap();

    harness.revoke().await.unwrap();

    assert_eq!(
        harness
            .organization_roles
            .find_one(&Spec::and([for_user(MEMBER), for_organization(ORG)]))
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        harness.events.of_type::<OrganizationRoleRevoked>(),
        vec![OrganizationRoleRevoked {
            user_id: MEMBER,
            organization_id: ORG,
            role: Admin
        }]
    );
}

#[tokio::test]
async fn fails_does_not_have_organization_role_when_the_role_isnt_held() {
    let harness = Harness::new();

    assert_eq!(
        harness.revoke().await,
        Err(DoesNotHaveOrganizationRole {
            user_id: MEMBER,
            organization_id: ORG,
            role: Admin
        }
        .into())
    );
}
