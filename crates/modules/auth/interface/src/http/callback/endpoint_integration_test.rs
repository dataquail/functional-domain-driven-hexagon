// The happy path needs a live issuer (Playwright's login spec); this pins the guard that runs
// before any exchange: a callback without our sealed state cookie is a 401.
use contracts::auth::CallbackParams;
use contracts::http_errors::Unauthorized;
use pretty_assertions::assert_eq;
use test_support::client::ErrorResponse;
use test_support::server::ServerSuite;

const SUITE: ServerSuite = ServerSuite::new(&["auth.sessions", "user.users"]);

#[tokio::test]
async fn rejects_a_callback_with_no_oidc_state_cookie_as_401_unauthorized() {
    let server = SUITE.start().await;

    let (status, body) = server
        .client
        .endpoint("auth", "callback")
        .query(&CallbackParams {
            code: Some("authorization-code".to_owned()),
            state: Some("csrf-state".to_owned()),
            ..CallbackParams::default()
        })
        .send_raw()
        .await;

    let error = ErrorResponse { status, body };
    assert_eq!(
        error.decode::<Unauthorized>(),
        Some(Unauthorized::with_message("Missing OIDC state cookie"))
    );
}
