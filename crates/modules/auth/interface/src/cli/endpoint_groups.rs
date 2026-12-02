use axum::Router;
use axum::extract::FromRef;
use cqrs::CommandBus;
use platform_infra::http::{UnknownEndpoint, endpoint, route};

use super::device_start::endpoint::device_start_endpoint;
use super::device_token::endpoint::device_token_endpoint;

/// The CLI-facing `cliAuth` group; it reads the auth module's http deps from the router it joins.
pub fn cli_auth_routes<S>(router: Router<S>) -> Result<Router<S>, UnknownEndpoint>
where
    S: Clone + Send + Sync + 'static,
    CommandBus: FromRef<S>,
{
    let router = route(
        router,
        endpoint("cliAuth", "deviceStart")?,
        "CliAuthLive.deviceStart",
        device_start_endpoint,
    );
    Ok(route(
        router,
        endpoint("cliAuth", "deviceToken")?,
        "CliAuthLive.deviceToken",
        device_token_endpoint,
    ))
}
