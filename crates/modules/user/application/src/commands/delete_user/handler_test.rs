use cqrs::testing::RecordingEventBus;
use kernel::ddd::UserId;
use kernel::testing::{CryptoFake, FixedClock};
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use user_domain::ports::repositories::user_repository::UserRepository;
use user_domain::user::errors::UserNotFound;
use user_domain::user::events::UserDeleted;
use user_domain::user::specification::with_id;
use user_infrastructure::repositories::user::repository_fake::UserRepositoryFake;
use uuid::Uuid;

use super::command::{DeleteUserCommand, DeleteUserError};
use super::handler::delete_user_handler;
use crate::commands::create_user::command::{CreateUserCommand, CreatedUserId};
use crate::commands::create_user::handler::create_user_handler;

const UNKNOWN: UserId = UserId::new(Uuid::nil());

struct Harness {
    users: UserRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new() -> Self {
        Self {
            users: UserRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn create(&self) -> UserId {
        let command = CreateUserCommand {
            email: "alice@example.com".to_owned(),
            country: Some("USA".to_owned()),
            street: Some("123 Main St".to_owned()),
            postal_code: Some("12345".to_owned()),
        };
        let bus = self.events.bus();
        let (clock, crypto) = (FixedClock::new(), CryptoFake::new());
        let CreatedUserId(id) = create_user_handler(
            &self.users,
            &bus,
            &self.unit_of_work,
            &clock,
            &crypto,
            command,
        )
        .await
        .unwrap();
        id
    }

    async fn delete(&self, user_id: UserId) -> Result<(), DeleteUserError> {
        let command = DeleteUserCommand { user_id };
        delete_user_handler(&self.users, &self.events.bus(), &self.unit_of_work, command)
            .await
            .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn removes_the_user_and_publishes_user_deleted() {
    let harness = Harness::new();
    let id = harness.create().await;

    harness.delete(id).await.unwrap();

    assert_eq!(harness.users.find_one(&with_id(id)).await.unwrap(), None);
    assert_eq!(
        harness.events.of_type::<UserDeleted>(),
        vec![UserDeleted { user_id: id }]
    );
}

#[tokio::test]
async fn fails_user_not_found_when_the_user_does_not_exist() {
    let harness = Harness::new();

    assert_eq!(
        harness.delete(UNKNOWN).await,
        Err(DeleteUserError::UserNotFound(UserNotFound {
            user_id: UNKNOWN
        }))
    );
}

#[tokio::test]
async fn does_not_publish_a_user_deleted_event_when_the_lookup_fails() {
    let harness = Harness::new();

    let _ = harness.delete(UNKNOWN).await;

    assert_eq!(harness.events.of_type::<UserDeleted>(), vec![]);
}
