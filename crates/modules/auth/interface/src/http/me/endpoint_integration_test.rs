use contracts::auth_session::CurrentUserResponse;
use pretty_assertions::assert_eq;
use test_support::server::ServerSuite;

const SUITE: ServerSuite = ServerSuite::new(&["user.users", "platform.roles"]).seeding_callers();

#[tokio::test]
async fn returns_the_fake_admin_current_user() {
    let server = SUITE.start().await;

    let me: CurrentUserResponse = server
        .client
        .endpoint("authSession", "me")
        .send()
        .await
        .unwrap();

    assert_eq!(
        me.user_id.to_string(),
        "00000000-0000-0000-0000-000000000001"
    );
    assert!(me.is_super_admin);
}
