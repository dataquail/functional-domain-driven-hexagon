use contracts::user::{
    CreateUserPayload, CreateUserResponse, FindUsersParams, PaginatedUsers, UserNotFoundError,
};
use pretty_assertions::assert_eq;
use test_support::server::ServerSuite;
use uuid::Uuid;

const SUITE: ServerSuite = ServerSuite::new(&["user.users"]);

#[tokio::test]
async fn removes_the_user() {
    let server = SUITE.start().await;
    let payload = CreateUserPayload {
        email: "alice@example.com".to_owned(),
        country: "USA".to_owned(),
        street: "123 Main St".to_owned(),
        postal_code: "12345".to_owned(),
    };
    let created: CreateUserResponse = server
        .client
        .endpoint("user", "create")
        .payload(&payload)
        .send()
        .await
        .unwrap();

    server
        .client
        .endpoint("user", "delete")
        .path("id", created.id)
        .send_empty()
        .await
        .unwrap();

    let after: PaginatedUsers = server
        .client
        .endpoint("user", "find")
        .query(&FindUsersParams {
            page: 1,
            page_size: 10,
        })
        .send()
        .await
        .unwrap();
    assert_eq!(after.total, 0);
}

#[tokio::test]
async fn returns_404_user_not_found_error_for_unknown_id() {
    let server = SUITE.start().await;

    let error = server
        .client
        .endpoint("user", "delete")
        .path("id", Uuid::nil())
        .send_empty()
        .await
        .unwrap_err();

    assert_eq!(
        error
            .decode::<UserNotFoundError>()
            .map(|error| error.message),
        Some("User 00000000-0000-0000-0000-000000000000 not found".to_owned())
    );
}
