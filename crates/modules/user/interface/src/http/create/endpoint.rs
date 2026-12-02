use axum::extract::State;
use contracts::ids::UserId;
use contracts::user::{CreateUserPayload, CreateUserResponse, UserAlreadyExistsError};
use cqrs::CommandBus;
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, Payload, recover_persistence_unavailable};
use user_application::commands::create_user::command::{
    CreateUserCommand, CreateUserError, CreatedUserId,
};

fn to_http(error: CreateUserError) -> HttpFailure {
    match error {
        CreateUserError::UserAlreadyExists(exists) => {
            HttpFailure::declared(&UserAlreadyExistsError {
                message: format!("A user with email {} already exists", exists.email),
                email: exists.email,
            })
        }
        CreateUserError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

pub async fn create_endpoint(
    Caller(_): Caller,
    State(command_bus): State<CommandBus>,
    Payload(payload): Payload<CreateUserPayload>,
) -> Result<ApiJson<CreateUserResponse>, HttpFailure> {
    let CreatedUserId(id) = command_bus
        .execute(CreateUserCommand {
            email: payload.email,
            country: Some(payload.country),
            street: Some(payload.street),
            postal_code: Some(payload.postal_code),
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(ApiJson(CreateUserResponse {
        id: UserId::new(id.into_uuid()),
    }))
}
