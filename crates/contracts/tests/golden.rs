//! The Rust types against the wire the TS contracts produce (`pnpm contracts:golden`).
#![cfg(test)]
#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use contracts::decode::{self, DecodeFailure, DecodeKind};
use contracts::endpoints::{Api, ENDPOINTS, Method};
use contracts::*;
use pretty_assertions::assert_eq;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

fn fixture(relative: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("golden")
        .join(relative);
    let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

fn strings(relative: &str) -> Vec<String> {
    fixture(relative)
        .as_array()
        .unwrap()
        .iter()
        .map(|wire| wire.as_str().unwrap().to_owned())
        .collect()
}

fn roundtrip<T: Serialize + DeserializeOwned>(wire: &str) -> T {
    let value: T = serde_json::from_str(wire).unwrap_or_else(|error| panic!("{wire}: {error}"));
    assert_eq!(serde_json::to_string(&value).unwrap(), wire);
    value
}

macro_rules! success_fixture {
    ($test:ident, $file:literal, [$($ty:ty),+ $(,)?]) => {
        #[test]
        fn $test() {
            let wires = strings(concat!("fixtures/success/", $file, ".json"));
            let mut wires = wires.iter();
            $( roundtrip::<$ty>(wires.next().unwrap()); )+
            assert!(wires.next().is_none(), "a fixture has no Rust type paired with it");
        }
    };
}

success_fixture!(
    todos_successes_are_byte_equal,
    "todos",
    [todos::Todo, todos::GetSuccess, todos::GetSuccess]
);
success_fixture!(
    user_successes_are_byte_equal,
    "user",
    [
        user::User,
        user::User,
        user::CreateUserResponse,
        user::PaginatedUsers
    ]
);
success_fixture!(
    organization_successes_are_byte_equal,
    "organization",
    [
        organization::Organization,
        organization::Organization,
        organization::FindMineSuccess,
        organization::CreateOrganizationResponse,
        organization::InviteUserResponse,
        organization::OrganizationMembersResponse,
        organization::PendingInvitationsResponse,
    ]
);
success_fixture!(
    organization_admin_successes_are_byte_equal,
    "organization_admin",
    [organization_admin::PaginatedOrganizations]
);
success_fixture!(
    invitations_successes_are_byte_equal,
    "invitations",
    [invitations::AcceptInvitationResponse]
);
success_fixture!(
    auth_session_successes_are_byte_equal,
    "auth_session",
    [auth_session::CurrentUserResponse]
);
success_fixture!(
    auth_tokens_successes_are_byte_equal,
    "auth_tokens",
    [
        auth_tokens::CreateApiTokenResponse,
        auth_tokens::CreateApiTokenResponse,
        auth_tokens::ListSuccess,
    ]
);
success_fixture!(
    billing_successes_are_byte_equal,
    "billing",
    [billing::SubscriptionResponse, billing::SubscriptionResponse]
);
success_fixture!(
    cli_auth_successes_are_byte_equal,
    "cli_auth",
    [
        cli_auth::DeviceStartResponse,
        cli_auth::DeviceTokenResponse,
        cli_auth::DeviceTokenResponse,
    ]
);
success_fixture!(
    cli_organization_successes_are_byte_equal,
    "cli_organization",
    [cli_organization::ListMineSuccess]
);
success_fixture!(
    cli_todos_successes_are_byte_equal,
    "cli_todos",
    [cli_todos::CliTodo, cli_todos::ListSuccess]
);

fn check_error<T: Serialize + DeserializeOwned + TaggedApiError>(
    wire: &str,
    tag: &str,
    status: u64,
) {
    let error: T = roundtrip(wire);
    assert_eq!(T::TAG, tag);
    assert_eq!(error.tag(), tag);
    assert_eq!(u64::from(error.status()), status);
    assert_eq!(error.body_json(), wire);
    assert_eq!(error.body(), serde_json::from_str::<Value>(wire).unwrap());
}

fn error_fixtures(relative: &str) -> Vec<(String, u64, String)> {
    fixture(relative)
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["tag"].as_str().unwrap().to_owned(),
                entry["status"].as_u64().unwrap(),
                entry["wire"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

macro_rules! dispatch_error {
    ($tag:expr, $status:expr, $wire:expr, [$($path:path),+ $(,)?]) => {{
        let tag: &str = $tag;
        let mut matched = false;
        $(
            if tag == <$path as TaggedApiError>::TAG {
                check_error::<$path>($wire, tag, $status);
                matched = true;
            }
        )+
        assert!(matched, "no Rust error for tag {tag}");
    }};
}

#[test]
fn contract_errors_are_byte_equal_with_their_status() {
    for (tag, status, wire) in error_fixtures("fixtures/errors/contract.json") {
        dispatch_error!(
            &tag,
            status,
            &wire,
            [
                todos::TodoNotFoundError,
                user::UserAlreadyExistsError,
                user::UserNotFoundError,
                organization::OrganizationNotFoundError,
                organization::OrganizationNotDeletedError,
                organization::InvitationNotFoundError,
                organization::InvitationGoneError,
                organization::MembershipNotFoundError,
                organization::OrganizationRoleConflictError,
                organization::SuperAdminCannotOwnOrganizationError,
                billing::SubscriptionNotFoundError,
                billing::SubscriptionAlreadyExistsError,
                cli_auth::DeviceAuthorizationPending,
                cli_auth::DeviceTokenExpired,
                cli_auth::DeviceCodeNotFound,
                cli_todos::CliTodoNotFoundError,
            ]
        );
    }
}

#[test]
fn generic_errors_are_byte_equal_with_their_status() {
    use contracts::http_errors::*;
    let fixtures = error_fixtures("fixtures/errors/generic.json");
    assert_eq!(fixtures.len(), ALL.len() * 2);
    for (tag, status, wire) in fixtures {
        assert!(
            ALL.contains(&(tag.as_str(), u16::try_from(status).unwrap())),
            "{tag}"
        );
        dispatch_error!(
            &tag,
            status,
            &wire,
            [
                BadRequest,
                Unauthorized,
                PaymentRequired,
                Forbidden,
                NotFound,
                MethodNotAllowed,
                NotAcceptable,
                ProxyAuthenticationRequired,
                RequestTimeout,
                Conflict,
                Gone,
                LengthRequired,
                PreconditionFailed,
                PayloadTooLarge,
                URITooLong,
                UnsupportedMediaType,
                RangeNotSatisfiable,
                ExpectationFailed,
                UnprocessableEntity,
                TooEarly,
                TooManyRequests,
                RequestHeaderFieldsTooLarge,
                UnavailableForLegalReasons,
                InternalServerError,
                NotImplemented,
                BadGateway,
                ServiceUnavailable,
                GatewayTimeout,
                HTTPVersionNotSupported,
            ]
        );
    }
}

#[test]
fn a_generic_error_built_without_a_message_still_encodes_one() {
    assert_eq!(
        http_errors::Unauthorized::new().body_json(),
        r#"{"_tag":"Unauthorized","message":""}"#
    );
    assert_eq!(
        http_errors::ServiceUnavailable::with_message("Auth store is unavailable").body_json(),
        r#"{"_tag":"ServiceUnavailable","message":"Auth store is unavailable"}"#
    );
}

fn without_nulls(value: Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .into_iter()
                .filter(|(_, value)| !value.is_null())
                .collect(),
        ),
        other => other,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Input {
    Payload,
    PayloadAcceptanceOnly,
    Query,
}

fn check_inputs<T: Serialize + DeserializeOwned + Validate>(name: &str, input: Input) {
    let cases = fixture(&format!("fixtures/inputs/{name}.json"));
    for case in cases.as_array().unwrap() {
        let raw = &case["input"];
        let decoded: Result<T, DecodeFailure> = match input {
            Input::Payload | Input::PayloadAcceptanceOnly => {
                decode::decode_payload(None, serde_json::to_string(raw).unwrap().as_bytes())
            }
            Input::Query => {
                decode::decode_query(raw.as_object().unwrap().iter().flat_map(|(key, value)| {
                    match value {
                        Value::Array(values) => values
                            .iter()
                            .map(|value| (key.clone(), value.as_str().unwrap().to_owned()))
                            .collect::<Vec<_>>(),
                        value => vec![(key.clone(), value.as_str().unwrap().to_owned())],
                    }
                }))
            }
        };
        let expected_ok = case["ok"].as_bool().unwrap();
        match decoded {
            Ok(value) => {
                assert!(
                    expected_ok,
                    "{name} {raw}: Rust accepts what Effect rejects: {}",
                    case["issue"]
                );
                if input == Input::PayloadAcceptanceOnly {
                    continue;
                }
                let expected: Value =
                    serde_json::from_str(case["decoded"].as_str().unwrap()).unwrap();
                assert_eq!(
                    serde_json::to_value(&value).unwrap(),
                    without_nulls(expected),
                    "{name} {raw}"
                );
            }
            Err(failure) => {
                assert!(
                    !expected_ok,
                    "{name} {raw}: Rust rejects what Effect accepts: {failure}"
                );
                let kind = match input {
                    Input::Payload | Input::PayloadAcceptanceOnly => DecodeKind::Payload,
                    Input::Query => DecodeKind::Query,
                };
                assert!(matches!(failure, DecodeFailure::Schema { kind: k, .. } if k == kind));
                assert_eq!(
                    (failure.status(), failure.body(), failure.content_type()),
                    (400, String::new(), None)
                );
            }
        }
    }
}

#[test]
fn payloads_validate_exactly_as_their_schemas() {
    check_inputs::<todos::CreateTodoPayload>("CreateTodoPayload", Input::Payload);
    check_inputs::<todos::UpdateTodoPayload>("UpdateTodoPayload", Input::Payload);
    check_inputs::<cli_todos::CliCreateTodoPayload>("CliCreateTodoPayload", Input::Payload);
    check_inputs::<user::CreateUserPayload>("CreateUserPayload", Input::Payload);
    check_inputs::<organization::CreateOrganizationPayload>(
        "CreateOrganizationPayload",
        Input::Payload,
    );
    check_inputs::<organization::InviteUserPayload>("InviteUserPayload", Input::Payload);
    check_inputs::<auth_tokens::CreateApiTokenPayload>("CreateApiTokenPayload", Input::Payload);
    check_inputs::<auth_device::DeviceApprovalPayload>("DeviceApprovalPayload", Input::Payload);
    check_inputs::<cli_auth::DeviceTokenPayload>("DeviceTokenPayload", Input::Payload);
    check_inputs::<billing::StartSubscriptionPayload>(
        "StartSubscriptionPayload",
        Input::PayloadAcceptanceOnly,
    );
}

#[test]
fn queries_validate_exactly_as_their_schemas() {
    check_inputs::<user::FindUsersParams>("FindUsersParams", Input::Query);
    check_inputs::<organization_admin::FindAllOrganizationsParams>(
        "FindAllOrganizationsParams",
        Input::Query,
    );
    check_inputs::<auth::CallbackParams>("CallbackParams", Input::Query);
}

#[test]
fn the_endpoint_table_matches_the_apis() {
    let expected = fixture("fixtures/endpoints.json");
    let expected = expected.as_array().unwrap();
    assert_eq!(ENDPOINTS.len(), expected.len());
    for (endpoint, expected) in ENDPOINTS.iter().zip(expected) {
        let api = match endpoint.api {
            Api::Domain => "domain",
            Api::Cli => "cli",
        };
        let errors: Vec<Value> = endpoint
            .errors
            .iter()
            .map(|(tag, status)| serde_json::json!({ "tag": tag, "status": status }))
            .collect();
        let actual = serde_json::json!({
            "api": api,
            "group": endpoint.group,
            "name": endpoint.name,
            "method": endpoint.method.as_str(),
            "path": endpoint.path,
            "auth": endpoint.auth,
            "payload": endpoint.payload,
            "success": [{ "status": decode::SUCCESS_STATUS, "body": endpoint.success_body }],
            "errors": errors,
        });
        assert_eq!(&actual, expected);
    }
    let method_of = |group, name| endpoints::find(group, name).map(|endpoint| endpoint.method);
    assert_eq!(method_of("cliTodos", "complete"), Some(Method::Post));
}

fn probe(name: &str) -> Value {
    let probes = fixture("fixtures/wire.json");
    probes
        .as_array()
        .unwrap()
        .iter()
        .find(|probe| probe["name"] == name)
        .cloned()
        .unwrap_or_else(|| panic!("no probe named {name}"))
}

fn response(name: &str) -> (u16, Option<String>, String) {
    let probe = probe(name);
    (
        u16::try_from(probe["status"].as_u64().unwrap()).unwrap(),
        probe["contentType"].as_str().map(str::to_owned),
        probe["body"].as_str().unwrap().to_owned(),
    )
}

#[test]
fn decode_failures_answer_as_effect_does() {
    let schema = DecodeFailure::schema(DecodeKind::Payload, "x");
    let expected = (
        schema.status(),
        schema.content_type().map(str::to_owned),
        schema.body(),
    );
    for name in [
        "payload fails its schema",
        "payload is not json",
        "payload is empty",
        "payload type mismatch",
        "payload is a json array",
        "payload is json null",
        "empty-struct payload with no body",
        "query fails its schema",
        "query missing a key",
        "query repeated key",
        "query empty value",
        "query literal flag rejected",
        "query flag empty",
        "query key without a value",
    ] {
        assert_eq!(response(name), expected, "{name}");
    }

    let unsupported = DecodeFailure::UnsupportedMediaType {
        media_type: decode::normalize_media_type("text/plain;charset=UTF-8"),
    };
    assert_eq!(
        response("payload with an unsupported content-type"),
        (
            415,
            unsupported.content_type().map(str::to_owned),
            unsupported.body()
        )
    );
    assert_eq!(
        decode::normalize_media_type(" Application/JSON; charset=utf-8"),
        "application/json"
    );
}

#[test]
fn defects_undeclared_failures_and_unknown_routes_are_empty() {
    let empty = |status| (status, None, String::new());
    assert_eq!(response("defect"), empty(decode::DEFECT_STATUS));
    assert_eq!(
        response("undeclared typed failure"),
        empty(decode::DEFECT_STATUS)
    );
    assert_eq!(
        response("unknown route"),
        empty(decode::ROUTE_NOT_FOUND_STATUS)
    );
    assert_eq!(
        response("known path, unknown method"),
        empty(decode::ROUTE_NOT_FOUND_STATUS)
    );
    assert_eq!(response("success void"), empty(decode::SUCCESS_STATUS));
    assert_eq!(
        response("success void on a public post"),
        empty(decode::SUCCESS_STATUS)
    );
}

#[test]
fn declared_errors_and_auth_failures_answer_with_their_body() {
    let json = Some(decode::JSON_CONTENT_TYPE.to_owned());
    let rendered = |error: &dyn ApiError| (error.status(), json.clone(), error.body_json());
    let unauthorized = http_errors::Unauthorized::new();
    for name in [
        "no credential",
        "auth runs before payload decoding",
        "auth runs before params decoding",
    ] {
        assert_eq!(response(name), rendered(&unauthorized), "{name}");
    }
    assert_eq!(
        response("auth store down"),
        rendered(&http_errors::ServiceUnavailable::with_message(
            "Auth store is unavailable"
        ))
    );
    assert_eq!(
        response("declared contract error"),
        rendered(&todos::TodoNotFoundError {
            message: "Todo not found".to_owned()
        })
    );
    assert_eq!(
        response("declared generic error without message"),
        rendered(&http_errors::NotFound::new())
    );
    assert_eq!(
        response("declared generic error with message"),
        rendered(&http_errors::Forbidden::with_message("Not a member"))
    );
    let organization_id = "0190a3c2-5f1e-7c4b-9d2a-1b3c4d5e6f70".parse().unwrap();
    assert_eq!(
        response("declared error with extra fields"),
        rendered(&organization::OrganizationNotFoundError {
            organization_id,
            message: "Organization not found".to_owned(),
        })
    );
}

#[test]
fn json_successes_carry_the_json_content_type() {
    for name in [
        "success array",
        "success object",
        "payload with extra keys",
        "payload without content-type",
    ] {
        let (status, content_type, body) = response(name);
        assert_eq!(
            (status, content_type.as_deref()),
            (200, Some(decode::JSON_CONTENT_TYPE)),
            "{name}"
        );
        assert!(!body.is_empty());
    }
    let (_, _, body) = response("success array");
    roundtrip::<todos::GetSuccess>(&body);
    let (_, _, body) = response("payload is trimmed before it is checked");
    assert_eq!(roundtrip::<todos::Todo>(&body).title, "padded");
}

#[test]
fn path_ids_that_are_not_uuids_are_not_schema_failures() {
    assert_eq!(response("path param is not a uuid").0, 200);
    let params = [("orgId", "not-a-uuid")];
    let lookup = |name: &str| {
        params
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    };
    let failure = todos::OrgParams::from_path(lookup).unwrap_err();
    assert_eq!(
        failure,
        DecodeFailure::MalformedId {
            param: "orgId",
            value: "not-a-uuid".to_owned()
        }
    );
    assert_eq!((failure.status(), failure.body()), (500, String::new()));

    let echoed = response("percent-encoded path param").2;
    assert_eq!(echoed, r#"{"organizationId":"a b/c"}"#);
    let params = [("token", "a b/c")];
    let lookup = |name: &str| {
        params
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    };
    let token = invitations::TokenParams::from_path(lookup).unwrap();
    assert_eq!(token.token, "a b/c");
}

#[test]
fn hand_built_values_encode_to_the_fixtures() {
    let instant = |raw| DateTimeUtc::parse(raw).unwrap();
    let user = user::User {
        id: "0190a3c2-5f1e-7c4b-9d2a-1b3c4d5e6f72".parse().unwrap(),
        email: "ada@example.com".to_owned(),
        address: None,
        created_at: DateTimeUtc::from_unix_millis(0).unwrap(),
        updated_at: instant("1970-01-01T00:00:00Z"),
    };
    assert_eq!(
        serde_json::to_string(&user).unwrap(),
        strings("fixtures/success/user.json")[1]
    );

    let subscription = billing::SubscriptionResponse {
        id: "0190a3c2-5f1e-7c4b-9d2a-1b3c4d5e6f74".parse().unwrap(),
        organization_id: "0190a3c2-5f1e-7c4b-9d2a-1b3c4d5e6f70".parse().unwrap(),
        status: "active".to_owned(),
        current_period_end: Some(instant("2024-07-01T01:59:59.000+02:00")),
    };
    assert_eq!(
        serde_json::to_string(&subscription).unwrap(),
        strings("fixtures/success/billing.json")[0]
    );

    let gone = organization::InvitationGoneError {
        reason: organization::InvitationGoneReason::Expired,
        message: "Invitation expired".to_owned(),
    };
    let expected = error_fixtures("fixtures/errors/contract.json")
        .into_iter()
        .find(|(_, _, wire)| wire.contains("expired"))
        .unwrap();
    assert_eq!((gone.status(), gone.body_json()), (410, expected.2));
}

#[test]
fn null_and_absent_differ_only_where_the_schema_says_so() {
    let missing_nullable =
        r#"{"id":"0190a3c2-5f1e-7c4b-9d2a-1b3c4d5e6f75","token":"t","prefix":"p"}"#;
    assert!(serde_json::from_str::<auth_tokens::CreateApiTokenResponse>(missing_nullable).is_err());
    let payload: auth_tokens::CreateApiTokenPayload = decode::decode_payload(
        Some("application/json"),
        br#"{"label":"CI","expiresInDays":null}"#,
    )
    .unwrap();
    assert_eq!(payload.expires_in_days, None);
    assert_eq!(
        serde_json::to_string(&payload).unwrap(),
        r#"{"label":"CI"}"#
    );
}
