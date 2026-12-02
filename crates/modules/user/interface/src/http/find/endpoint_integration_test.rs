use contracts::user::{CreateUserPayload, CreateUserResponse, FindUsersParams, PaginatedUsers};
use pretty_assertions::assert_eq;
use test_support::server::ServerSuite;

const SUITE: ServerSuite = ServerSuite::new(&["user.users"]);

#[tokio::test]
async fn returns_a_paginated_list_after_creates() {
    let server = SUITE.start().await;
    for email in ["alice@example.com", "bob@example.com"] {
        let payload = CreateUserPayload {
            email: email.to_owned(),
            country: "USA".to_owned(),
            street: "123 Main St".to_owned(),
            postal_code: "12345".to_owned(),
        };
        server
            .client
            .endpoint("user", "create")
            .payload(&payload)
            .send::<CreateUserResponse>()
            .await
            .unwrap();
    }

    let page: PaginatedUsers = server
        .client
        .endpoint("user", "find")
        .query(&FindUsersParams {
            page: 1,
            page_size: 10,
        })
        .send()
        .await
        .unwrap();

    assert_eq!((page.page, page.page_size, page.total), (1, 10, 2));
    let mut emails: Vec<&str> = page.users.iter().map(|user| user.email.as_str()).collect();
    emails.sort_unstable();
    assert_eq!(emails, vec!["alice@example.com", "bob@example.com"]);
}
