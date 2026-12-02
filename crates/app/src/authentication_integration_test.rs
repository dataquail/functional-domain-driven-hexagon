use auth_module::platform::{MintApiTokenCommand, SignInCommand};
use platform_infra::auth::CookieCodec;
use platform_infra::config::Config;
use pretty_assertions::assert_eq;
use test_support::fakes::SUPER_ADMIN_CALLER_ID;
use test_support::server::{FIXED_CLOCK_START, ServerSuite, TestServer};

const SUITE: ServerSuite = ServerSuite::new(&[
    "auth.sessions",
    "auth.auth_identities",
    "auth.api_tokens",
    "user.users",
    "platform.roles",
])
.seeding_callers()
.with_live_authentication();

const CLOCKED: ServerSuite = SUITE.with_fixed_clock();

const TOUCH_THRESHOLD_SECONDS: i64 = 60;

const UNAUTHORIZED: (u16, &str) = (401, r#"{"_tag":"Unauthorized","message":""}"#);

fn super_admin_me() -> (u16, String) {
    (
        200,
        format!(r#"{{"userId":"{SUPER_ADMIN_CALLER_ID}","isSuperAdmin":true}}"#),
    )
}

async fn me(server: &TestServer, headers: &[(&str, String)]) -> (u16, String) {
    let request = headers.iter().fold(
        server.client.endpoint("authSession", "me"),
        |request, (name, value)| request.header(name, value.clone()),
    );
    let response = request.send_raw().await;
    server.drain().await;
    response
}

async fn minted_token(server: &TestServer) -> String {
    server
        .command_bus()
        .execute(MintApiTokenCommand {
            user_id: SUPER_ADMIN_CALLER_ID,
            label: "cli".to_owned(),
            expires_in_days: 1,
        })
        .await
        .unwrap()
        .token
}

async fn sealed_session(server: &TestServer) -> String {
    let signed_in = server
        .command_bus()
        .execute(SignInCommand {
            subject: "identity-subject".to_owned(),
            email: Some("super-admin@test.local".to_owned()),
            email_verified: true,
            ttl_seconds: 3600,
            absolute_ttl_seconds: 43200,
        })
        .await
        .unwrap();
    let config = Config::for_tests();
    let codec = CookieCodec::new(config.session_cookie_secret);
    format!(
        "{}={}",
        config.session_cookie_name,
        codec.sign(&signed_in.session_id.to_string())
    )
}

#[tokio::test]
async fn resolves_a_bearer_token_to_the_user_it_was_minted_for() {
    let server = SUITE.start().await;
    let token = minted_token(&server).await;

    let response = me(&server, &[("authorization", format!("Bearer {token}"))]).await;

    assert_eq!(response, super_admin_me());
}

#[tokio::test]
async fn refuses_an_unknown_bearer_token_as_401() {
    let server = SUITE.start().await;

    let (status, body) = me(
        &server,
        &[("authorization", "Bearer pat_unknown".to_owned())],
    )
    .await;

    assert_eq!((status, body.as_str()), UNAUTHORIZED);
}

#[tokio::test]
async fn resolves_a_signed_session_cookie_to_the_signed_in_user() {
    let server = SUITE.start().await;
    let cookie = sealed_session(&server).await;

    let response = me(&server, &[("cookie", cookie)]).await;

    assert_eq!(response, super_admin_me());
}

#[tokio::test]
async fn refuses_a_session_cookie_whose_seal_does_not_verify_as_401() {
    let server = SUITE.start().await;
    let cookie = sealed_session(&server).await;

    let (status, body) = me(&server, &[("cookie", format!("{cookie}x"))]).await;

    assert_eq!((status, body.as_str()), UNAUTHORIZED);
}

#[tokio::test]
async fn refuses_a_request_with_no_credential_as_401() {
    let server = SUITE.start().await;

    let (status, body) = me(&server, &[]).await;

    assert_eq!((status, body.as_str()), UNAUTHORIZED);
}

#[tokio::test]
async fn a_bearer_token_takes_precedence_over_a_session_cookie() {
    let server = SUITE.start().await;
    let token = minted_token(&server).await;

    let response = me(
        &server,
        &[
            ("cookie", "session=forged.value".to_owned()),
            ("authorization", format!("Bearer {token}")),
        ],
    )
    .await;

    assert_eq!(response, super_admin_me());
}

#[tokio::test]
async fn a_lookup_that_dies_answers_an_empty_500_not_a_503() {
    let server = SUITE.start().await;
    let token = minted_token(&server).await;
    server
        .database
        .batch_execute("ALTER TABLE auth.api_tokens RENAME COLUMN user_id TO owner_id")
        .await
        .unwrap();

    let response = me(&server, &[("authorization", format!("Bearer {token}"))]).await;
    server
        .database
        .batch_execute("ALTER TABLE auth.api_tokens RENAME COLUMN owner_id TO user_id")
        .await
        .unwrap();

    assert_eq!(response, (500, String::new()));
}

async fn seconds_since_start(server: &TestServer, sql: &str) -> i64 {
    let (last_used_at,): (i64,) = server.database.row(sql, &[]).await.unwrap();
    last_used_at - FIXED_CLOCK_START.unix_timestamp()
}

async fn token_last_used(server: &TestServer) -> i64 {
    seconds_since_start(
        server,
        "SELECT extract(epoch FROM last_used_at)::bigint FROM auth.api_tokens",
    )
    .await
}

async fn session_last_used(server: &TestServer) -> i64 {
    seconds_since_start(
        server,
        "SELECT extract(epoch FROM last_used_at)::bigint FROM auth.sessions",
    )
    .await
}

#[tokio::test]
async fn the_bearer_path_touches_the_token_after_the_response_once_the_threshold_has_passed() {
    let server = CLOCKED.start().await;
    let token = minted_token(&server).await;
    server.advance_clock(TOUCH_THRESHOLD_SECONDS + 1);

    let response = me(&server, &[("authorization", format!("Bearer {token}"))]).await;

    assert_eq!(response, super_admin_me());
    assert_eq!(token_last_used(&server).await, TOUCH_THRESHOLD_SECONDS + 1);
}

#[tokio::test]
async fn the_bearer_path_leaves_the_token_untouched_within_the_threshold() {
    let server = CLOCKED.start().await;
    let token = minted_token(&server).await;
    server.advance_clock(TOUCH_THRESHOLD_SECONDS - 1);

    let response = me(&server, &[("authorization", format!("Bearer {token}"))]).await;

    assert_eq!(response, super_admin_me());
    assert_eq!(token_last_used(&server).await, 0);
}

#[tokio::test]
async fn the_cookie_path_touches_the_session_after_the_response_once_the_threshold_has_passed() {
    let server = CLOCKED.start().await;
    let cookie = sealed_session(&server).await;
    server.advance_clock(TOUCH_THRESHOLD_SECONDS + 1);

    let response = me(&server, &[("cookie", cookie)]).await;

    assert_eq!(response, super_admin_me());
    assert_eq!(
        session_last_used(&server).await,
        TOUCH_THRESHOLD_SECONDS + 1
    );
}

#[tokio::test]
async fn the_cookie_path_leaves_the_session_untouched_within_the_threshold() {
    let server = CLOCKED.start().await;
    let cookie = sealed_session(&server).await;
    server.advance_clock(TOUCH_THRESHOLD_SECONDS - 1);

    let response = me(&server, &[("cookie", cookie)]).await;

    assert_eq!(response, super_admin_me());
    assert_eq!(session_last_used(&server).await, 0);
}
