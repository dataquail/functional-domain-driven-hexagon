use contracts::auth_device::DeviceApprovalPayload;
use contracts::cli_auth::{DeviceStartResponse, DeviceTokenPayload, DeviceTokenResponse};
use contracts::http_errors::NotFound;
use pretty_assertions::assert_eq;
use test_support::server::ServerSuite;

const SUITE: ServerSuite = ServerSuite::new(&[
    "auth.device_grants",
    "auth.api_tokens",
    "user.users",
    "platform.roles",
])
.seeding_callers();

#[tokio::test]
async fn approves_a_pending_grant_so_the_cli_can_then_exchange_it() {
    let server = SUITE.start().await;
    let started: DeviceStartResponse = server
        .client
        .endpoint("cliAuth", "deviceStart")
        .send()
        .await
        .unwrap();

    server
        .client
        .endpoint("authDevice", "approve")
        .payload(&DeviceApprovalPayload {
            user_code: started.user_code,
        })
        .send_empty()
        .await
        .unwrap();

    let token: DeviceTokenResponse = server
        .client
        .endpoint("cliAuth", "deviceToken")
        .payload(&DeviceTokenPayload {
            device_code: started.device_code,
        })
        .send()
        .await
        .unwrap();
    assert!(token.access_token.starts_with("pat_"));
}

#[tokio::test]
async fn fails_404_for_an_unknown_user_code() {
    let server = SUITE.start().await;

    let error = server
        .client
        .endpoint("authDevice", "approve")
        .payload(&DeviceApprovalPayload {
            user_code: "ZZZZ-9999".to_owned(),
        })
        .send_empty()
        .await
        .unwrap_err();

    assert_eq!(
        error.decode::<NotFound>(),
        Some(NotFound::with_message(
            "No pending device request for that code"
        ))
    );
}
