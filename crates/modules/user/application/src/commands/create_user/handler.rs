use cqrs::{AnyEvent, Defect, Failure, HandlerResult};
use kernel::ddd::UserId;
use kernel::ports::{Clock, Crypto, DomainEventBus};
use unit_of_work::{UnitOfWork, WithUnitOfWork};
use user_domain::ports::repositories::user_repository::UserRepository;
use user_domain::user::root_ops::{CreateInput, create};
use user_domain::user::value_objects::address_value_object::AddressValueObject;

use super::command::{CreateUserCommand, CreateUserError, CreatedUserId};

/// Builds an address only when all three fields are supplied; provisioning passes none.
fn address_of(
    command: &CreateUserCommand,
) -> Result<Option<AddressValueObject>, Failure<CreateUserError>> {
    match (&command.country, &command.street, &command.postal_code) {
        (Some(country), Some(street), Some(postal_code)) => {
            AddressValueObject::new(country, street, postal_code)
                .map(Some)
                .map_err(|invalid| Failure::Defect(Defect::new(invalid)))
        }
        _ => Ok(None),
    }
}

#[tracing::instrument(name = "createUserHandler", skip_all, fields(user.id))]
pub async fn create_user_handler(
    users: &dyn UserRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    crypto: &dyn Crypto,
    command: CreateUserCommand,
) -> HandlerResult<CreateUserCommand> {
    async move {
        let id = UserId::new(crypto.random_uuid_v4());
        tracing::Span::current().record("user.id", id.to_string());

        let address = address_of(&command)?;
        let outcome = create(CreateInput {
            id,
            email: command.email,
            address,
            now: clock.now(),
        });

        users
            .insert_one(&outcome.user)
            .await
            .map_err(|failure| failure.map_expected(CreateUserError::from))?;
        event_bus
            .dispatch(outcome.events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)?;
        Ok(CreatedUserId(id))
    }
    .with_unit_of_work(unit_of_work)
    .await
}
