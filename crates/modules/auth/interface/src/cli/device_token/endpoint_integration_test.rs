use contracts::auth_device::DeviceApprovalPayload;
use contracts::cli_auth::{
    DeviceAuthorizationPending, DeviceCodeNotFound, DeviceStartResponse, DeviceTokenPayload,
    DeviceTokenResponse, TokenType,
};
use pretty_assertions::assert_eq;
use test_support::server::{ServerSuite, TestServer};

const SUITE: ServerSuite = ServerSuite::new(&[
    "auth.device_grants",
    "auth.api_tokens",
    "user.users",
    "platform.roles",
])
.seeding_callers();

async fn start(server: &TestServer) -> DeviceStartResponse {
    server
        .client
        .endpoint("cliAuth", "deviceStart")
        .send()
        .await
        .unwrap()
}

fn poll(server: &TestServer, device_code: &str) -> test_support::client::ApiRequest {
    server
        .client
        .endpoint("cliAuth", "deviceToken")
        .payload(&DeviceTokenPayload {
            device_code: device_code.to_owned(),
        })
}

#[tokio::test]
async fn returns_authorization_pending_before_approval() {
    let server = SUITE.start().await;
    let started = start(&server).await;

    let error = poll(&server, &started.device_code)
        .send::<DeviceTokenResponse>()
        .await
        .unwrap_err();

    assert_eq!(
        error.decode::<DeviceAuthorizationPending>(),
        Some(DeviceAuthorizationPending {
            message: "authorization_pending".to_owned()
        })
    );
}

#[tokio::test]
async fn exchanges_an_approved_grant_for_a_working_bearer_token_single_use() {
    let server = SUITE.start().await;
    let started = start(&server).await;
    server
        .client
        .endpoint("authDevice", "approve")
        .payload(&DeviceApprovalPayload {
            user_code: started.user_code.clone(),
        })
        .send_empty()
        .await
        .unwrap();

    let token: DeviceTokenResponse = poll(&server, &started.device_code).send().await.unwrap();

    assert!(token.access_token.starts_with("pat_"));
    assert_eq!(token.token_type, TokenType::Bearer);
    let second = poll(&server, &started.device_code)
        .send::<DeviceTokenResponse>()
        .await
        .unwrap_err();
    assert_eq!(
        second.decode::<DeviceCodeNotFound>(),
        Some(DeviceCodeNotFound {
            message: "invalid device code".to_owned()
        })
    );
}

#[tokio::test]
async fn rejects_an_unknown_device_code() {
    let server = SUITE.start().await;

    let error = poll(&server, "not-a-real-code")
        .send::<DeviceTokenResponse>()
        .await
        .unwrap_err();

    assert_eq!(
        error.decode::<DeviceCodeNotFound>(),
        Some(DeviceCodeNotFound {
            message: "invalid device code".to_owned()
        })
    );
}
