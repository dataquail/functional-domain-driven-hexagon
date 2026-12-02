use authz::{AuthzError, ScopedAuthzError};
use axum::extract::State;
use contracts::cli_todos::{CliTodo, CliTodoNotFoundError, CompleteSuccess, OrgTodoParams};
use contracts::ids::TodoId as ContractTodoId;
use cqrs::CommandBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, AppAuthz, HasPermissions};
use platform_infra::auth::Caller;
use platform_infra::http::{
    ApiJson, HttpFailure, IntoHttpFailure, Path, recover_persistence_unavailable,
};
use todos_application::commands::complete_todo::command::{CompleteTodoCommand, CompleteTodoError};
use todos_application::policies::policies::TodoResource;
use todos_application::policies::resource_resolvers::TodoResourceId;
use todos_domain::todo::id::TodoId;

fn todo_not_found(todo_id: TodoId) -> HttpFailure {
    HttpFailure::declared(&CliTodoNotFoundError {
        message: format!("Todo with id {todo_id} not found"),
    })
}

/// A missing or cross-tenant todo is the CLI's 404, not the generic one.
fn authz_failure(todo_id: TodoId) -> impl FnOnce(ScopedAuthzError<AppAuthz>) -> HttpFailure {
    move |error| match error {
        AuthzError::ResourceMissing(_) => todo_not_found(todo_id),
        other => other.into_http_failure(),
    }
}

fn to_http(error: CompleteTodoError) -> HttpFailure {
    match error {
        CompleteTodoError::TodoNotFound(missing) => todo_not_found(missing.todo_id),
        CompleteTodoError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// Completing is an update-gated action on the `todo` resource.
pub async fn complete_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgTodoParams>,
    State(permissions): State<HasPermissions>,
    State(command_bus): State<CommandBus>,
) -> Result<ApiJson<CompleteSuccess>, HttpFailure> {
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
        .execute(CompleteTodoCommand {
            todo_id,
            organization_id,
            user_id: caller.user_id,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(ApiJson(CliTodo {
        id: ContractTodoId::new(todo.id.into_uuid()),
        title: todo.title,
        completed: todo.completed,
    }))
}
