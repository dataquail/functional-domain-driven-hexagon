use axum::extract::State;
use contracts::ids::UserId as ContractUserId;
use contracts::user::{UserIdParams, UserNotFoundError};
use cqrs::CommandBus;
use kernel::ddd::UserId;
use platform_infra::auth::Caller;
use platform_infra::http::{EmptyBody, HttpFailure, Path, recover_persistence_unavailable};
use user_application::commands::delete_user::command::{DeleteUserCommand, DeleteUserError};

fn to_http(error: DeleteUserError) -> HttpFailure {
    match error {
        DeleteUserError::UserNotFound(missing) => HttpFailure::declared(&UserNotFoundError {
            user_id: ContractUserId::new(missing.user_id.into_uuid()),
            message: format!("User {} not found", missing.user_id),
        }),
        DeleteUserError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

pub async fn delete_endpoint(
    Caller(_): Caller,
    Path(params): Path<UserIdParams>,
    State(command_bus): State<CommandBus>,
) -> Result<EmptyBody, HttpFailure> {
    command_bus
        .execute(DeleteUserCommand {
            user_id: UserId::new(params.id.into_uuid()),
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
