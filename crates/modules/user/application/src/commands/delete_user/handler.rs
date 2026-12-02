use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ports::DomainEventBus;
use unit_of_work::{UnitOfWork, WithUnitOfWork};
use user_domain::ports::repositories::user_repository::UserRepository;
use user_domain::user::errors::UserNotFound;
use user_domain::user::root_ops::mark_deleted;
use user_domain::user::specification::with_id;

use super::command::{DeleteUserCommand, DeleteUserError};

#[tracing::instrument(name = "deleteUserHandler", skip_all)]
pub async fn delete_user_handler(
    users: &dyn UserRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    command: DeleteUserCommand,
) -> HandlerResult<DeleteUserCommand> {
    async move {
        let user = users
            .find_one(&with_id(command.user_id))
            .await
            .map_err(|failure| failure.map_expected(DeleteUserError::from))?
            .ok_or_else(|| {
                DeleteUserError::from(UserNotFound {
                    user_id: command.user_id,
                })
            })?;

        let outcome = mark_deleted(&user);

        users
            .delete_one(user.id)
            .await
            .map_err(|failure| failure.map_expected(DeleteUserError::from))?;
        event_bus
            .dispatch(outcome.events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await
}
