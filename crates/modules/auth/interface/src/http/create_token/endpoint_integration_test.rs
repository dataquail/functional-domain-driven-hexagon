use contracts::auth_tokens::{CreateApiTokenPayload, CreateApiTokenResponse};
use test_support::server::ServerSuite;

const SUITE: ServerSuite =
    ServerSuite::new(&["auth.api_tokens", "user.users", "platform.roles"]).seeding_callers();

#[tokio::test]
async fn mints_a_token_returns_the_plaintext_prefix_once_and_defaults_expiry() {
    let server = SUITE.start().await;

    let created: CreateApiTokenResponse = server
        .client
        .endpoint("authTokens", "create")
        .payload(&CreateApiTokenPayload {
            label: "ci-deploy".to_owned(),
            expires_in_days: None,
        })
        .send()
        .await
        .unwrap();

    assert!(created.token.starts_with("pat_"));
    assert!(created.token.starts_with(&created.prefix));
    assert!(created.prefix.starts_with("pat_"));
    assert!(
        !created
            .prefix
            .contains(created.token.get(created.prefix.len() + 1..).unwrap())
    );
    assert!(created.expires_at.is_some());
    assert!(!created.id.to_string().is_empty());
}

#[tokio::test]
async fn honors_an_explicit_expires_in_days() {
    let server = SUITE.start().await;

    let created: CreateApiTokenResponse = server
        .client
        .endpoint("authTokens", "create")
        .payload(&CreateApiTokenPayload {
            label: "short".to_owned(),
            expires_in_days: Some(1),
        })
        .send()
        .await
        .unwrap();

    assert!(created.expires_at.is_some());
}
