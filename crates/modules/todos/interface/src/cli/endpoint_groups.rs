use std::sync::Arc;

use axum::Router;
use axum::extract::FromRef;
use cqrs::{CommandBus, QueryBus};
use kernel::ports::HasPermissions;
use platform_infra::auth::Authenticator;
use platform_infra::http::{UnknownEndpoint, endpoint, route};

use super::complete::endpoint::complete_endpoint;
use super::create::endpoint::create_endpoint;
use super::list::endpoint::list_endpoint;
use super::remove::endpoint::remove_endpoint;

/// The CLI's `cliTodos` group: the same gates and use cases as `todos`, in the CLI's own shapes.
pub fn cli_todos_routes<S>(router: Router<S>) -> Result<Router<S>, UnknownEndpoint>
where
    S: Clone + Send + Sync + 'static,
    CommandBus: FromRef<S>,
    QueryBus: FromRef<S>,
    HasPermissions: FromRef<S>,
    Arc<dyn Authenticator>: FromRef<S>,
{
    let group = "cliTodos";
    let router = route(
        router,
        endpoint(group, "list")?,
        "CliTodosLive.list",
        list_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "create")?,
        "CliTodosLive.create",
        create_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "complete")?,
        "CliTodosLive.complete",
        complete_endpoint,
    );
    Ok(route(
        router,
        endpoint(group, "remove")?,
        "CliTodosLive.remove",
        remove_endpoint,
    ))
}
