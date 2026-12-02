use cqrs::testing::RecordingEventBus;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use role_domain::ports::repositories::roles_repository::RolesRepository;
use role_domain::roles::errors::{AlreadyHasRole, CannotPromoteSelf};
use role_domain::roles::events::RoleGranted;
use role_domain::roles::role_value_object::RoleValueObject::SuperAdmin;
use role_domain::roles::specification::for_user;
use role_infrastructure::repositories::roles::repository_fake::RolesRepositoryFake;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{GrantRoleCommand, GrantRoleError};
use super::handler::grant_role_handler;

const TARGET: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ACTOR: UserId = UserId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));

struct Harness {
    roles: RolesRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new() -> Self {
        Self {
            roles: RolesRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn grant(&self, actor_user_id: UserId) -> Result<(), GrantRoleError> {
        grant_role_handler(
            &self.roles,
            &self.events.bus(),
            &self.unit_of_work,
            GrantRoleCommand {
                user_id: TARGET,
                role: SuperAdmin,
                actor_user_id,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn persists_the_role_and_publishes_role_granted() {
    let harness = Harness::new();

    harness.grant(ACTOR).await.unwrap();

    let roles = harness
        .roles
        .find_one(&for_user(TARGET))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(roles.roles, vec![SuperAdmin]);
    assert_eq!(
        harness.events.of_type::<RoleGranted>(),
        vec![RoleGranted {
            user_id: TARGET,
            role: SuperAdmin
        }]
    );
}

#[tokio::test]
async fn fails_cannot_promote_self_when_actor_equals_target() {
    let harness = Harness::new();

    assert_eq!(
        harness.grant(TARGET).await,
        Err(GrantRoleError::CannotPromoteSelf(CannotPromoteSelf {
            user_id: TARGET
        }))
    );
}

#[tokio::test]
async fn fails_already_has_role_when_the_role_is_already_granted() {
    let harness = Harness::new();
    harness.grant(ACTOR).await.unwrap();

    assert_eq!(
        harness.grant(ACTOR).await,
        Err(GrantRoleError::AlreadyHasRole(AlreadyHasRole {
            user_id: TARGET,
            role: SuperAdmin
        }))
    );
}
