use contracts::user::{CreateUserPayload, CreateUserResponse, UserAlreadyExistsError};
use pretty_assertions::assert_eq;
use test_support::server::ServerSuite;
use user_application::queries::find_users::query::FindUsersQuery;

const SUITE: ServerSuite = ServerSuite::new(&["user.users"]);

fn base_payload() -> CreateUserPayload {
    CreateUserPayload {
        email: "alice@example.com".to_owned(),
        country: "USA".to_owned(),
        street: "123 Main St".to_owned(),
        postal_code: "12345".to_owned(),
    }
}

#[tokio::test]
async fn creates_a_user_and_persists_it() {
    let server = SUITE.start().await;

    let created: CreateUserResponse = server
        .client
        .endpoint("user", "create")
        .payload(&base_payload())
        .send()
        .await
        .unwrap();

    let page = server
        .query_bus()
        .execute(FindUsersQuery {
            page: 1,
            page_size: 10,
        })
        .await
        .unwrap();
    let stored = page
        .users
        .iter()
        .find(|user| user.email == "alice@example.com")
        .unwrap();
    assert_eq!(stored.id.into_uuid(), created.id.into_uuid());
}

#[tokio::test]
async fn returns_409_user_already_exists_error_on_duplicate_email() {
    let server = SUITE.start().await;
    let create = || {
        server
            .client
            .endpoint("user", "create")
            .payload(&base_payload())
    };
    create().send::<CreateUserResponse>().await.unwrap();

    let error = create().send::<CreateUserResponse>().await.unwrap_err();

    assert_eq!(
        error.decode::<UserAlreadyExistsError>(),
        Some(UserAlreadyExistsError {
            email: "alice@example.com".to_owned(),
            message: "A user with email alice@example.com already exists".to_owned(),
        })
    );
}
