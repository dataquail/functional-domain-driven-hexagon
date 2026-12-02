use cqrs::testing::RecordingEventBus;
use kernel::ddd::{OrganizationId, Spec, UserId};
use kernel::testing::{CryptoFake, FixedClock};
use organization_domain::membership::events::MembershipCreated;
use organization_domain::organization::errors::SuperAdminCannotOwnOrganization;
use organization_domain::organization::events::OrganizationCreated;
use organization_domain::organization::specification::with_id;
use organization_domain::organization_roles::events::OrganizationRoleGranted;
use organization_domain::organization_roles::issued_role_value_object::IssuedRoleValueObject;
use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject::Admin;
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use organization_domain::{membership, organization_roles};
use organization_infrastructure::acl::platform_roles::acl_fake::PlatformRolesFake;
use organization_infrastructure::repositories::membership::repository_fake::MembershipRepositoryFake;
use organization_infrastructure::repositories::organization::repository_fake::OrganizationRepositoryFake;
use organization_infrastructure::repositories::organization_roles::repository_fake::OrganizationRolesRepositoryFake;
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{CreateOrganizationCommand, CreateOrganizationError, CreatedOrganizationId};
use super::handler::{CreateOrganizationDependencies, create_organization_handler};

const ACTOR: UserId = UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const SUPER_ADMIN: UserId = UserId::new(Uuid::from_u128(0x5555_5555_5555_5555_5555_5555_5555_5555));

struct Harness {
    platform_roles: PlatformRolesFake,
    organizations: OrganizationRepositoryFake,
    memberships: MembershipRepositoryFake,
    organization_roles: OrganizationRolesRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new() -> Self {
        Self {
            platform_roles: PlatformRolesFake::with_super_admins([SUPER_ADMIN]),
            organizations: OrganizationRepositoryFake::new(),
            memberships: MembershipRepositoryFake::new(),
            organization_roles: OrganizationRolesRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn create(
        &self,
        actor_user_id: UserId,
    ) -> Result<OrganizationId, CreateOrganizationError> {
        let (bus, clock, crypto) = (self.events.bus(), FixedClock::new(), CryptoFake::new());
        create_organization_handler(
            CreateOrganizationDependencies {
                platform_roles: &self.platform_roles,
                organizations: &self.organizations,
                memberships: &self.memberships,
                organization_roles: &self.organization_roles,
                event_bus: &bus,
                unit_of_work: &self.unit_of_work,
                clock: &clock,
                crypto: &crypto,
            },
            CreateOrganizationCommand {
                name: "Acme".to_owned(),
                actor_user_id,
            },
        )
        .await
        .map(|CreatedOrganizationId(id)| id)
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn inserts_an_org_returns_the_id_publishes_organization_created() {
    let harness = Harness::new();

    let id = harness.create(ACTOR).await.unwrap();

    let stored = harness
        .organizations
        .find_one(&with_id(id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((stored.id, stored.name.as_str()), (id, "Acme"));
    assert_eq!(
        harness.events.of_type::<OrganizationCreated>(),
        vec![OrganizationCreated {
            organization_id: id,
            name: "Acme".to_owned()
        }]
    );
}

#[tokio::test]
async fn creates_a_membership_for_the_creator_and_publishes_membership_created() {
    let harness = Harness::new();

    let id = harness.create(ACTOR).await.unwrap();

    let membership = harness
        .memberships
        .find_one(&Spec::and([
            membership::specification::for_user(ACTOR),
            membership::specification::for_organization(id),
        ]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (membership.user_id, membership.organization_id),
        (ACTOR, id)
    );
    assert_eq!(
        harness.events.of_type::<MembershipCreated>(),
        vec![MembershipCreated {
            user_id: ACTOR,
            organization_id: id
        }]
    );
}

#[tokio::test]
async fn grants_the_creator_the_admin_organization_role_and_publishes_organization_role_granted() {
    let harness = Harness::new();

    let id = harness.create(ACTOR).await.unwrap();

    let roles = harness
        .organization_roles
        .find_one(&Spec::and([
            organization_roles::specification::for_user(ACTOR),
            organization_roles::specification::for_organization(id),
        ]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        roles.roles,
        vec![IssuedRoleValueObject {
            role: Admin,
            issued_by: ACTOR
        }]
    );
    assert_eq!(
        harness.events.of_type::<OrganizationRoleGranted>(),
        vec![OrganizationRoleGranted {
            user_id: ACTOR,
            organization_id: id,
            role: Admin,
            issued_by: ACTOR
        }]
    );
}

#[tokio::test]
async fn rejects_with_super_admin_cannot_own_organization_when_caller_is_a_super_admin() {
    let harness = Harness::new();

    assert_eq!(
        harness.create(SUPER_ADMIN).await,
        Err(CreateOrganizationError::SuperAdminCannotOwnOrganization(
            SuperAdminCannotOwnOrganization {
                user_id: SUPER_ADMIN
            }
        ))
    );
}
