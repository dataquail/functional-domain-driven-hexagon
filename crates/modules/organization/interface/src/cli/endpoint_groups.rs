use std::sync::Arc;

use axum::Router;
use axum::extract::FromRef;
use cqrs::QueryBus;
use platform_infra::auth::Authenticator;
use platform_infra::http::{UnknownEndpoint, endpoint, route};

use super::find_mine::endpoint::find_mine_endpoint;

/// The CLI's `cliOrganization` group: authenticated by bearer token or cookie alike.
pub fn cli_organization_routes<S>(router: Router<S>) -> Result<Router<S>, UnknownEndpoint>
where
    S: Clone + Send + Sync + 'static,
    QueryBus: FromRef<S>,
    Arc<dyn Authenticator>: FromRef<S>,
{
    Ok(route(
        router,
        endpoint("cliOrganization", "listMine")?,
        "CliOrganizationLive.listMine",
        find_mine_endpoint,
    ))
}
