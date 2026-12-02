use axum::Router;
use axum::extract::Request;
use axum::handler::Handler;
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodFilter, on};
use contracts::endpoints::{Endpoint, Method};
use tracing::Instrument;

use crate::http::failure::DeclaredTag;

/// No endpoint of that group and name: a wiring error at boot.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("no endpoint {group}.{name} in the contracts")]
pub struct UnknownEndpoint {
    pub group: String,
    pub name: String,
}

/// The contract's declaration of `group.name`.
pub fn endpoint(group: &str, name: &str) -> Result<&'static Endpoint, UnknownEndpoint> {
    contracts::endpoints::find(group, name).ok_or_else(|| UnknownEndpoint {
        group: group.to_owned(),
        name: name.to_owned(),
    })
}

/// A contract path (`/orgs/:orgId/todos`) in axum's capture syntax (`/orgs/{orgId}/todos`).
pub fn axum_path(path: &str) -> String {
    path.split('/')
        .map(|segment| match segment.strip_prefix(':') {
            Some(name) => format!("{{{name}}}"),
            None => segment.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn method_filter(method: Method) -> MethodFilter {
    match method {
        Method::Get => MethodFilter::GET,
        Method::Post => MethodFilter::POST,
        Method::Put => MethodFilter::PUT,
        Method::Delete => MethodFilter::DELETE,
    }
}

async fn serve(
    endpoint: &'static Endpoint,
    span_name: &'static str,
    request: Request,
    next: Next,
) -> Response {
    let span = tracing::info_span!(
        "http.endpoint",
        otel.name = span_name,
        http.request.method = endpoint.method.as_str(),
        http.route = endpoint.path,
    );
    let response = next.run(request).instrument(span).await;
    match response.extensions().get::<DeclaredTag>() {
        Some(DeclaredTag(tag)) if !endpoint.declares(tag) => {
            tracing::error!(
                tag,
                endpoint = span_name,
                "an endpoint failed with an error it does not declare"
            );
            (StatusCode::INTERNAL_SERVER_ERROR, ()).into_response()
        }
        _ => response,
    }
}

/// Mounts `handler` at the endpoint's method and path, inside a span named for the TS
/// `Effect.fn` label (`TodosLive.create`), answering an undeclared error as an empty 500.
pub fn route<H, T, S>(
    router: Router<S>,
    endpoint: &'static Endpoint,
    span_name: &'static str,
    handler: H,
) -> Router<S>
where
    H: Handler<T, S>,
    T: 'static,
    S: Clone + Send + Sync + 'static,
{
    let method_router = on(method_filter(endpoint.method), handler).layer(middleware::from_fn(
        move |request: Request, next: Next| serve(endpoint, span_name, request, next),
    ));
    router.route(&axum_path(endpoint.path), method_router)
}

async fn not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

/// An unknown route, or a known path with another method, is an empty 404.
pub fn api_router<S: Clone + Send + Sync + 'static>(router: Router<S>) -> Router<S> {
    router
        .fallback(not_found)
        .method_not_allowed_fallback(not_found)
}
