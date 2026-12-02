use cqrs::testing::RecordingEventBus;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use role_domain::ports::repositories::roles_repository::RolesRepository;
use role_domain::roles::errors::DoesNotHaveRole;
use role_domain::roles::events::RoleRevoked;
use role_domain::roles::role_value_object::RoleValueObject::SuperAdmin;
use role_domain::roles::specification::for_user;
use role_infrastructure::repositories::roles::repository_fake::RolesRepositoryFake;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{RevokeRoleCommand, RevokeRoleError};
use super::handler::revoke_role_handler;
use crate::commands::grant_role::command::GrantRoleCommand;
use crate::commands::grant_role::handler::grant_role_handler;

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

    async fn grant(&self) {
        let command = GrantRoleCommand {
            user_id: TARGET,
            role: SuperAdmin,
            actor_user_id: ACTOR,
        };
        grant_role_handler(&self.roles, &self.events.bus(), &self.unit_of_work, command)
            .await
            .unwrap();
    }

    async fn revoke(&self) -> Result<(), RevokeRoleError> {
        let command = RevokeRoleCommand {
            user_id: TARGET,
            role: SuperAdmin,
        };
        revoke_role_handler(&self.roles, &self.events.bus(), &self.unit_of_work, command)
            .await
            .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn removes_the_role_and_publishes_role_revoked() {
    let harness = Harness::new();
    harness.grant().await;

    harness.revoke().await.unwrap();

    // Revoking the only role leaves no rows, so the aggregate no longer resolves.
    assert_eq!(
        harness.roles.find_one(&for_user(TARGET)).await.unwrap(),
        None
    );
    assert_eq!(
        harness.events.of_type::<RoleRevoked>(),
        vec![RoleRevoked {
            user_id: TARGET,
            role: SuperAdmin
        }]
    );
}

#[tokio::test]
async fn fails_does_not_have_role_when_the_role_is_not_held() {
    let harness = Harness::new();

    assert_eq!(
        harness.revoke().await,
        Err(RevokeRoleError::DoesNotHaveRole(DoesNotHaveRole {
            user_id: TARGET,
            role: SuperAdmin
        }))
    );
}
