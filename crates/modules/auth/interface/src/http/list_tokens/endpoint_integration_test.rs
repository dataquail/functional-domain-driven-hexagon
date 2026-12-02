use contracts::auth_tokens::{ApiTokenSummary, CreateApiTokenPayload, CreateApiTokenResponse};
use pretty_assertions::assert_eq;
use test_support::server::ServerSuite;

const SUITE: ServerSuite =
    ServerSuite::new(&["auth.api_tokens", "user.users", "platform.roles"]).seeding_callers();

#[tokio::test]
async fn returns_the_caller_s_minted_tokens_without_secrets() {
    let server = SUITE.start().await;
    let created: CreateApiTokenResponse = server
        .client
        .endpoint("authTokens", "create")
        .payload(&CreateApiTokenPayload {
            label: "ci".to_owned(),
            expires_in_days: None,
        })
        .send()
        .await
        .unwrap();

    let (_, body) = server
        .client
        .endpoint("authTokens", "list")
        .send_raw()
        .await;
    let tokens: Vec<ApiTokenSummary> = serde_json::from_str(&body).unwrap();

    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].id, created.id);
    assert_eq!(tokens[0].label, "ci");
    assert_eq!(tokens[0].prefix, created.prefix);
    let raw: Vec<serde_json::Value> = serde_json::from_str(&body).unwrap();
    assert_eq!(raw[0].get("token"), None);
}

#[tokio::test]
async fn is_empty_before_any_token_is_minted() {
    let server = SUITE.start().await;

    let tokens: Vec<ApiTokenSummary> = server
        .client
        .endpoint("authTokens", "list")
        .send()
        .await
        .unwrap();

    assert_eq!(tokens.len(), 0);
}
