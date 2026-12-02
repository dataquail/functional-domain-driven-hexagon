use authz::{AuthzError, ScopedAuthzError};
use axum::extract::State;
use contracts::cli_todos::{CliTodoNotFoundError, OrgTodoParams};
use cqrs::CommandBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, AppAuthz, HasPermissions};
use platform_infra::auth::Caller;
use platform_infra::http::{
    EmptyBody, HttpFailure, IntoHttpFailure, Path, recover_persistence_unavailable,
};
use todos_application::commands::delete_todo::command::{DeleteTodoCommand, DeleteTodoError};
use todos_application::policies::policies::TodoResource;
use todos_application::policies::resource_resolvers::TodoResourceId;
use todos_domain::todo::id::TodoId;

fn todo_not_found(todo_id: TodoId) -> HttpFailure {
    HttpFailure::declared(&CliTodoNotFoundError {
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

fn to_http(error: DeleteTodoError) -> HttpFailure {
    match error {
        DeleteTodoError::TodoNotFound(missing) => todo_not_found(missing.todo_id),
        DeleteTodoError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// The `todo` resolver loads the row scoped to (orgId, id), so membership is checked against the
/// todo's real organization before the command runs.
pub async fn remove_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgTodoParams>,
    State(permissions): State<HasPermissions>,
    State(command_bus): State<CommandBus>,
) -> Result<EmptyBody, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    let todo_id = TodoId::new(params.id.into_uuid());
    permissions
        .has_scoped_permissions::<TodoResource>(
            &caller,
            Action::Delete,
            &TodoResourceId {
                organization_id,
                todo_id,
            },
        )
        .await
        .map_err(authz_failure(todo_id))?;
    command_bus
        .execute(DeleteTodoCommand {
            todo_id,
            organization_id,
            user_id: caller.user_id,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
