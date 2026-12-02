use authz::{AuthzError, ScopedAuthzError};
use axum::extract::State;
use contracts::ids::TodoId as ContractTodoId;
use contracts::todos::{OrgTodoParams, Todo, TodoNotFoundError, UpdateSuccess, UpdateTodoPayload};
use cqrs::CommandBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, AppAuthz, HasPermissions};
use platform_infra::auth::Caller;
use platform_infra::http::{
    ApiJson, HttpFailure, IntoHttpFailure, Path, Payload, recover_persistence_unavailable,
};
use todos_application::commands::update_todo::command::{UpdateTodoCommand, UpdateTodoError};
use todos_application::policies::policies::TodoResource;
use todos_application::policies::resource_resolvers::TodoResourceId;
use todos_domain::todo::id::TodoId;

fn todo_not_found(todo_id: TodoId) -> HttpFailure {
    HttpFailure::declared(&TodoNotFoundError {
        message: format!("Todo with id {todo_id} not found"),
    })
}

/// A missing or cross-tenant todo is the contract's 404, not the generic one.
fn authz_failure(todo_id: TodoId) -> impl FnOnce(ScopedAuthzError<AppAuthz>) -> HttpFailure {
    move |error| match error {
        AuthzError::ResourceMissing(_) => todo_not_found(todo_id),
        other => other.into_http_failure(),
    }
}

fn to_http(error: UpdateTodoError) -> HttpFailure {
    match error {
        UpdateTodoError::TodoNotFound(missing) => todo_not_found(missing.todo_id),
        UpdateTodoError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// The `todo` resolver loads the row scoped to (orgId, id), so membership is checked against the
/// todo's real organization before the command runs.
pub async fn update_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgTodoParams>,
    State(permissions): State<HasPermissions>,
    State(command_bus): State<CommandBus>,
    Payload(payload): Payload<UpdateTodoPayload>,
) -> Result<ApiJson<UpdateSuccess>, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    let todo_id = TodoId::new(params.id.into_uuid());
    permissions
        .has_scoped_permissions::<TodoResource>(
            &caller,
            Action::Update,
            &TodoResourceId {
                organization_id,
                todo_id,
            },
        )
        .await
        .map_err(authz_failure(todo_id))?;
    let todo = command_bus
        .execute(UpdateTodoCommand {
            todo_id,
            organization_id,
            title: payload.title,
            completed: payload.completed,
            user_id: caller.user_id,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(ApiJson(Todo {
        id: ContractTodoId::new(todo.id.into_uuid()),
        title: todo.title,
        completed: todo.completed,
    }))
}
