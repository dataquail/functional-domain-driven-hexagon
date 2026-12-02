use contracts::auth_tokens::{ApiTokenSummary, CreateApiTokenPayload, CreateApiTokenResponse};
use contracts::http_errors::NotFound;
use pretty_assertions::assert_eq;
use test_support::server::{ServerSuite, TestServer};

const SUITE: ServerSuite =
    ServerSuite::new(&["auth.api_tokens", "user.users", "platform.roles"]).seeding_callers();

async fn mint(server: &TestServer) -> CreateApiTokenResponse {
    server
        .client
        .endpoint("authTokens", "create")
        .payload(&CreateApiTokenPayload {
            label: "ci".to_owned(),
            expires_in_days: None,
        })
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn revokes_a_token_so_it_drops_out_of_the_listing() {
    let server = SUITE.start().await;
    let created = mint(&server).await;

    server
        .client
        .endpoint("authTokens", "revoke")
        .path("id", created.id)
        .send_empty()
        .await
        .unwrap();

    let tokens: Vec<ApiTokenSummary> = server
        .client
        .endpoint("authTokens", "list")
        .send()
        .await
        .unwrap();
    assert_eq!(tokens.len(), 0);
}

#[tokio::test]
async fn a_second_revoke_now_absent_fails_404_not_found() {
    let server = SUITE.start().await;
    let created = mint(&server).await;
    let revoke = || {
        server
            .client
            .endpoint("authTokens", "revoke")
            .path("id", created.id)
    };
    revoke().send_empty().await.unwrap();

    let error = revoke().send_empty().await.unwrap_err();

    assert_eq!(
        error.decode::<NotFound>(),
        Some(NotFound::with_message("API token not found"))
    );
}

#[tokio::test]
async fn revoking_an_unknown_id_fails_404_not_found() {
    let server = SUITE.start().await;

    let error = server
        .client
        .endpoint("authTokens", "revoke")
        .path("id", "99999999-9999-9999-9999-999999999999")
        .send_empty()
        .await
        .unwrap_err();

    assert_eq!(
        error.decode::<NotFound>(),
        Some(NotFound::with_message("API token not found"))
    );
}
