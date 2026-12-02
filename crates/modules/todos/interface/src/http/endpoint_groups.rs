use std::sync::Arc;

use axum::Router;
use axum::extract::FromRef;
use cqrs::{CommandBus, QueryBus};
use kernel::ports::HasPermissions;
use platform_infra::auth::Authenticator;
use platform_infra::http::{UnknownEndpoint, endpoint, route};

use super::create::endpoint::create_endpoint;
use super::delete::endpoint::delete_endpoint;
use super::get::endpoint::get_endpoint;
use super::update::endpoint::update_endpoint;

/// The `todos` group: authenticated, and authorized per endpoint against the `todoCollection`
/// and `todo` resources.
pub fn todos_routes<S>(router: Router<S>) -> Result<Router<S>, UnknownEndpoint>
where
    S: Clone + Send + Sync + 'static,
    CommandBus: FromRef<S>,
    QueryBus: FromRef<S>,
    HasPermissions: FromRef<S>,
    Arc<dyn Authenticator>: FromRef<S>,
{
    let group = "todos";
    let router = route(
        router,
        endpoint(group, "get")?,
        "TodosLive.get",
        get_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "create")?,
        "TodosLive.create",
        create_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "update")?,
        "TodosLive.update",
        update_endpoint,
    );
    Ok(route(
        router,
        endpoint(group, "delete")?,
        "TodosLive.delete",
        delete_endpoint,
    ))
}
