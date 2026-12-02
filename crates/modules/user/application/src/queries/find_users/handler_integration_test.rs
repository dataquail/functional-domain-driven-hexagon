use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::OffsetDateTime;
use time::macros::datetime;
use user_domain::ports::repositories::user_repository::UserRepository;
use user_domain::user::root_ops::{CreateInput, create};
use user_domain::user::value_objects::address_value_object::AddressValueObject;
use user_infrastructure::repositories::user::repository_live::UserRepositoryLive;
use uuid::Uuid;

use super::handler::find_users_handler;
use super::query::FindUsersQuery;

async fn seed(repository: &UserRepositoryLive, id: u128, email: &str, now: OffsetDateTime) {
    let user = create(CreateInput {
        id: UserId::new(Uuid::from_u128(id)),
        email: email.to_owned(),
        address: Some(AddressValueObject::new("USA", "123 Main St", "12345").unwrap()),
        now,
    })
    .user;
    repository.insert_one(&user).await.unwrap();
}

async fn seeded_database() -> database::Database {
    let database = integration_database(&["user.users"]).await;
    let repository = UserRepositoryLive::new(database.clone());
    seed(
        &repository,
        1,
        "alice@example.com",
        datetime!(2025-01-01 0:00 UTC),
    )
    .await;
    seed(
        &repository,
        2,
        "bob@example.com",
        datetime!(2025-02-01 0:00 UTC),
    )
    .await;
    seed(
        &repository,
        3,
        "carol@example.com",
        datetime!(2025-03-01 0:00 UTC),
    )
    .await;
    database
}

fn emails(page: &super::query::UsersPage) -> Vec<&str> {
    page.users.iter().map(|user| user.email.as_str()).collect()
}

#[tokio::test]
async fn returns_rows_ordered_by_created_at_desc_with_paging_metadata() {
    let database = seeded_database().await;

    let page = find_users_handler(
        &database,
        FindUsersQuery {
            page: 1,
            page_size: 2,
        },
    )
    .await
    .unwrap();

    assert_eq!((page.page, page.page_size, page.total), (1, 2, 3));
    assert_eq!(emails(&page), vec!["carol@example.com", "bob@example.com"]);
}

#[tokio::test]
async fn returns_the_correct_page_when_offset() {
    let database = seeded_database().await;

    let page = find_users_handler(
        &database,
        FindUsersQuery {
            page: 2,
            page_size: 2,
        },
    )
    .await
    .unwrap();

    assert_eq!(page.total, 3);
    assert_eq!(emails(&page), vec!["alice@example.com"]);
}

#[tokio::test]
async fn returns_total_0_and_empty_users_when_the_table_is_empty() {
    let database = integration_database(&["user.users"]).await;

    let page = find_users_handler(
        &database,
        FindUsersQuery {
            page: 1,
            page_size: 10,
        },
    )
    .await
    .unwrap();

    assert_eq!((page.total, page.users), (0, vec![]));
}
