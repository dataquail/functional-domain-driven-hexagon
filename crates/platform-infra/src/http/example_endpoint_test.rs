//! A worked example of an endpoint module written on this crate, and the wire it answers with.

use std::sync::Arc;

use async_trait::async_trait;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::{FromRef, State};
use axum::http::{HeaderMap, Request, StatusCode, header};
use contracts::ids::{OrganizationId, TodoId};
use contracts::todos::{CreateTodoPayload, OrgParams, OrgTodoParams, Todo, TodoNotFoundError};
use contracts::user::FindUsersParams;
use cqrs::Defect;
use kernel::ddd::PersistenceUnavailable;
use kernel::ports::{CurrentUser, Forbidden};
use pretty_assertions::assert_eq;
use tower::ServiceExt;
use uuid::Uuid;

use crate::auth::{AuthFailure, Authenticator, Caller};
use crate::http::{
    ApiJson, EmptyBody, HttpFailure, Path, Payload, Query, UnknownEndpoint, api_router, endpoint,
    route,
};
use crate::testing::FakeAuthenticator;

#[derive(Clone)]
struct AppState {
    authenticator: Arc<dyn Authenticator>,
}

impl FromRef<AppState> for Arc<dyn Authenticator> {
    fn from_ref(state: &AppState) -> Self {
        Arc::clone(&state.authenticator)
    }
}

async fn create_todo(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    Payload(payload): Payload<CreateTodoPayload>,
) -> Result<ApiJson<Todo>, HttpFailure> {
    let _: (CurrentUser, OrganizationId) = (caller, params.org_id);
    match payload.title.as_str() {
        "forbidden" => Err(Forbidden {
            message: "Not permitted: Todo.create".to_owned(),
        }
        .into_http()),
        "store down" => Err(PersistenceUnavailable::new("connection refused").into()),
        "undeclared" => Err(HttpFailure::declared(&TodoNotFoundError {
            message: "not declared by create".to_owned(),
        })),
        "boom" => Err(Defect::msg("a bug").into()),
        _ => Ok(ApiJson(Todo {
            id: TodoId::new(Uuid::from_u128(7)),
            title: payload.title,
            completed: false,
        })),
    }
}

async fn delete_todo(
    Caller(_): Caller,
    Path(params): Path<OrgTodoParams>,
) -> Result<EmptyBody, HttpFailure> {
    if params.id == TodoId::new(Uuid::nil()) {
        return Err(HttpFailure::declared(&TodoNotFoundError {
            message: "Todo not found".to_owned(),
        }));
    }
    Ok(EmptyBody)
}

async fn find_users(
    Caller(_): Caller,
    Query(query): Query<FindUsersParams>,
    State(_): State<AppState>,
) -> ApiJson<(i64, i64)> {
    ApiJson((query.page, query.page_size))
}

trait IntoHttp {
    fn into_http(self) -> HttpFailure;
}

impl<T: crate::http::IntoHttpFailure> IntoHttp for T {
    fn into_http(self) -> HttpFailure {
        self.into_http_failure()
    }
}

fn routes() -> Result<Router<AppState>, UnknownEndpoint> {
    let router = Router::new();
    let router = route(
        router,
        endpoint("todos", "create")?,
        "TodosLive.create",
        create_todo,
    );
    let router = route(
        router,
        endpoint("todos", "delete")?,
        "TodosLive.delete",
        delete_todo,
    );
    let router = route(
        router,
        endpoint("user", "find")?,
        "UserLive.find",
        find_users,
    );
    Ok(api_router(router))
}

struct Refusing;

#[async_trait]
impl Authenticator for Refusing {
    async fn authenticate(&self, _: &HeaderMap) -> Result<CurrentUser, AuthFailure> {
        Err(AuthFailure::Unauthorized)
    }
}

fn app(authenticator: Arc<dyn Authenticator>) -> Router {
    routes().unwrap().with_state(AppState { authenticator })
}

struct Answer {
    status: StatusCode,
    content_type: Option<String>,
    body: String,
}

async fn send(app: Router, request: Request<Body>) -> Answer {
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|value| value.to_str().unwrap().to_owned());
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    Answer {
        status,
        content_type,
        body: String::from_utf8(body.to_vec()).unwrap(),
    }
}

const ORG: &str = "11111111-1111-1111-1111-111111111111";

fn post(path: &str, content_type: Option<&str>, body: &str) -> Request<Body> {
    let mut request = Request::post(path);
    if let Some(content_type) = content_type {
        request = request.header(header::CONTENT_TYPE, content_type);
    }
    request.body(Body::from(body.to_owned())).unwrap()
}

async fn create(title_json: &str) -> Answer {
    send(
        app(Arc::new(FakeAuthenticator::super_admin())),
        post(
            &format!("/orgs/{ORG}/todos"),
            Some("application/json"),
            title_json,
        ),
    )
    .await
}

#[tokio::test]
async fn a_success_is_a_200_json_body_in_field_order() {
    let answer = create(r#"{"title":"  Write the plan  "}"#).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.content_type.as_deref(), Some("application/json"));
    assert_eq!(
        answer.body,
        r#"{"id":"00000000-0000-0000-0000-000000000007","title":"Write the plan","completed":false}"#
    );
}

#[tokio::test]
async fn a_declared_error_is_its_status_and_tagged_body() {
    let forbidden = create(r#"{"title":"forbidden"}"#).await;
    assert_eq!(forbidden.status, StatusCode::FORBIDDEN);
    assert_eq!(forbidden.content_type.as_deref(), Some("application/json"));
    assert_eq!(
        forbidden.body,
        r#"{"_tag":"Forbidden","message":"Not permitted: Todo.create"}"#
    );

    let unavailable = create(r#"{"title":"store down"}"#).await;
    assert_eq!(unavailable.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        unavailable.body,
        r#"{"_tag":"ServiceUnavailable","message":"connection refused"}"#
    );
}

#[tokio::test]
async fn an_undeclared_error_and_a_defect_are_an_empty_500() {
    for title in ["undeclared", "boom"] {
        let answer = create(&format!(r#"{{"title":"{title}"}}"#)).await;
        assert_eq!(
            (answer.status, answer.content_type, answer.body),
            (StatusCode::INTERNAL_SERVER_ERROR, None, String::new())
        );
    }
}

#[tokio::test]
async fn a_payload_that_fails_its_schema_is_an_empty_400() {
    for body in [r#"{"title":"   "}"#, "", "not json", "[]", r#"{"title":3}"#] {
        let answer = create(body).await;
        assert_eq!(
            (answer.status, answer.content_type, answer.body),
            (StatusCode::BAD_REQUEST, None, String::new()),
            "{body:?}"
        );
    }
}

#[tokio::test]
async fn another_media_type_is_a_415_naming_it() {
    let answer = send(
        app(Arc::new(FakeAuthenticator::super_admin())),
        post(
            &format!("/orgs/{ORG}/todos"),
            Some("Text/Plain; charset=utf-8"),
            r#"{"title":"x"}"#,
        ),
    )
    .await;
    assert_eq!(answer.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(answer.content_type.as_deref(), Some("text/plain"));
    assert_eq!(answer.body, "Unsupported content-type: text/plain");
}

#[tokio::test]
async fn an_absent_content_type_reads_as_json() {
    let answer = send(
        app(Arc::new(FakeAuthenticator::super_admin())),
        post(&format!("/orgs/{ORG}/todos"), None, r#"{"title":"x"}"#),
    )
    .await;
    assert_eq!(answer.status, StatusCode::OK);
}

#[tokio::test]
async fn the_credential_is_checked_before_anything_else_is_decoded() {
    let answer = send(
        app(Arc::new(Refusing)),
        post("/orgs/not-a-uuid/todos", Some("text/plain"), "garbage"),
    )
    .await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    assert_eq!(answer.body, r#"{"_tag":"Unauthorized","message":""}"#);
}

#[tokio::test]
async fn a_void_success_is_an_empty_200_without_a_content_type() {
    let request = Request::delete(format!("/orgs/{ORG}/todos/{ORG}"))
        .body(Body::empty())
        .unwrap();
    let answer = send(app(Arc::new(FakeAuthenticator::member())), request).await;
    assert_eq!(
        (answer.status, answer.content_type, answer.body),
        (StatusCode::OK, None, String::new())
    );
}

#[tokio::test]
async fn a_path_id_that_is_not_a_uuid_answers_the_ts_servers_empty_500() {
    let request = Request::delete(format!("/orgs/{ORG}/todos/nope"))
        .body(Body::empty())
        .unwrap();
    let answer = send(app(Arc::new(FakeAuthenticator::member())), request).await;
    assert_eq!(
        (answer.status, answer.body),
        (StatusCode::INTERNAL_SERVER_ERROR, String::new())
    );
}

#[tokio::test]
async fn the_query_is_form_decoded_and_a_repeated_key_fails() {
    let ok = send(
        app(Arc::new(FakeAuthenticator::super_admin())),
        Request::get("/users?page=2&pageSize=+10")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!((ok.status, ok.body.as_str()), (StatusCode::OK, "[2,10]"));

    let repeated = send(
        app(Arc::new(FakeAuthenticator::super_admin())),
        Request::get("/users?page=1&page=2&pageSize=10")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(repeated.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn an_unknown_route_and_another_method_on_a_known_path_are_an_empty_404() {
    let unknown = send(
        app(Arc::new(FakeAuthenticator::super_admin())),
        Request::get("/nowhere").body(Body::empty()).unwrap(),
    )
    .await;
    let wrong_method = send(
        app(Arc::new(FakeAuthenticator::super_admin())),
        Request::patch(format!("/orgs/{ORG}/todos"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    for answer in [unknown, wrong_method] {
        assert_eq!(
            (answer.status, answer.content_type, answer.body),
            (StatusCode::NOT_FOUND, None, String::new())
        );
    }
}
