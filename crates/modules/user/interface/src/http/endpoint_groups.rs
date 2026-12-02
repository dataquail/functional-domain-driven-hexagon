use std::sync::Arc;

use axum::Router;
use axum::extract::FromRef;
use cqrs::{CommandBus, QueryBus};
use platform_infra::auth::Authenticator;
use platform_infra::http::{UnknownEndpoint, endpoint, route};

use super::create::endpoint::create_endpoint;
use super::delete::endpoint::delete_endpoint;
use super::find::endpoint::find_endpoint;

/// The `user` group: authenticated, no authorization check.
pub fn user_routes<S>(router: Router<S>) -> Result<Router<S>, UnknownEndpoint>
where
    S: Clone + Send + Sync + 'static,
    CommandBus: FromRef<S>,
    QueryBus: FromRef<S>,
    Arc<dyn Authenticator>: FromRef<S>,
{
    let router = route(
        router,
        endpoint("user", "find")?,
        "UserLive.find",
        find_endpoint,
    );
    let router = route(
        router,
        endpoint("user", "create")?,
        "UserLive.create",
        create_endpoint,
    );
    Ok(route(
        router,
        endpoint("user", "delete")?,
        "UserLive.delete",
        delete_endpoint,
    ))
}
