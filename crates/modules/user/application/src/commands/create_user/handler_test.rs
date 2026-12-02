use cqrs::testing::RecordingEventBus;
use kernel::testing::{CryptoFake, FixedClock};
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use user_domain::ports::repositories::user_repository::UserRepository;
use user_domain::user::errors::UserAlreadyExists;
use user_domain::user::events::UserCreated;
use user_domain::user::specification::with_id;
use user_domain::user::value_objects::address_value_object::AddressValueObject;
use user_infrastructure::repositories::user::repository_fake::UserRepositoryFake;

use super::command::{CreateUserCommand, CreateUserError, CreatedUserId};
use super::handler::create_user_handler;

struct Harness {
    users: UserRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
    clock: FixedClock,
    crypto: CryptoFake,
}

impl Harness {
    fn new() -> Self {
        Self {
            users: UserRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
            clock: FixedClock::new(),
            crypto: CryptoFake::new(),
        }
    }

    async fn create(&self, command: CreateUserCommand) -> Result<CreatedUserId, CreateUserError> {
        create_user_handler(
            &self.users,
            &self.events.bus(),
            &self.unit_of_work,
            &self.clock,
            &self.crypto,
            command,
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

fn base_command() -> CreateUserCommand {
    CreateUserCommand {
        email: "alice@example.com".to_owned(),
        country: Some("USA".to_owned()),
        street: Some("123 Main St".to_owned()),
        postal_code: Some("12345".to_owned()),
    }
}

#[tokio::test]
async fn inserts_a_user_and_returns_the_generated_id() {
    let harness = Harness::new();

    let CreatedUserId(id) = harness.create(base_command()).await.unwrap();

    let stored = harness.users.find_one(&with_id(id)).await.unwrap().unwrap();
    assert_eq!(stored.email, "alice@example.com");
}

#[tokio::test]
async fn publishes_exactly_one_user_created_event_carrying_the_email_and_address() {
    let harness = Harness::new();

    let CreatedUserId(id) = harness.create(base_command()).await.unwrap();

    assert_eq!(
        harness.events.of_type::<UserCreated>(),
        vec![UserCreated {
            user_id: id,
            email: "alice@example.com".to_owned(),
            address: Some(AddressValueObject::new("USA", "123 Main St", "12345").unwrap()),
        }]
    );
}

#[tokio::test]
async fn provisions_an_address_less_user_when_no_address_fields_are_given() {
    let harness = Harness::new();
    let command = CreateUserCommand {
        email: "jit@example.com".to_owned(),
        country: None,
        street: None,
        postal_code: None,
    };

    let CreatedUserId(id) = harness.create(command).await.unwrap();

    let stored = harness.users.find_one(&with_id(id)).await.unwrap().unwrap();
    assert_eq!(
        (stored.email.as_str(), stored.address),
        ("jit@example.com", None)
    );
}

#[tokio::test]
async fn fails_user_already_exists_when_the_email_is_taken() {
    let harness = Harness::new();
    harness.create(base_command()).await.unwrap();

    assert_eq!(
        harness.create(base_command()).await,
        Err(CreateUserError::UserAlreadyExists(UserAlreadyExists {
            email: "alice@example.com".to_owned()
        }))
    );
}

#[tokio::test]
async fn does_not_publish_an_event_when_insert_fails() {
    let harness = Harness::new();
    harness.create(base_command()).await.unwrap();

    let _ = harness.create(base_command()).await;

    assert_eq!(harness.events.of_type::<UserCreated>().len(), 1);
}
