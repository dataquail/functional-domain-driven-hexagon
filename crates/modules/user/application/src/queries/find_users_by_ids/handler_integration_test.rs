use std::collections::BTreeSet;

use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::macros::datetime;
use user_domain::ports::repositories::user_repository::UserRepository;
use user_domain::user::root_ops::{CreateInput, create};
use user_domain::user::value_objects::address_value_object::AddressValueObject;
use user_infrastructure::repositories::user::repository_live::UserRepositoryLive;
use uuid::Uuid;

use super::handler::find_users_by_ids_handler;
use super::query::FindUsersByIdsQuery;

fn id(n: u128) -> UserId {
    UserId::new(Uuid::from_u128(n))
}

#[tokio::test]
async fn returns_only_the_users_whose_ids_are_in_the_list() {
    let database = integration_database(&["user.users"]).await;
    let repository = UserRepositoryLive::new(database.clone());
    for (n, email) in [
        (1, "alice@example.com"),
        (2, "bob@example.com"),
        (3, "carol@example.com"),
    ] {
        let user = create(CreateInput {
            id: id(n),
            email: email.to_owned(),
            address: Some(AddressValueObject::new("USA", "123 Main St", "12345").unwrap()),
            now: datetime!(2025-01-01 0:00 UTC),
        })
        .user;
        repository.insert_one(&user).await.unwrap();
    }

    let users = find_users_by_ids_handler(
        &database,
        FindUsersByIdsQuery {
            ids: vec![id(1), id(3)],
        },
    )
    .await
    .unwrap();

    let emails: BTreeSet<&str> = users.iter().map(|user| user.email.as_str()).collect();
    assert_eq!(
        emails,
        BTreeSet::from(["alice@example.com", "carol@example.com"])
    );
}

#[tokio::test]
async fn returns_empty_for_an_empty_id_list() {
    let database = integration_database(&["user.users"]).await;

    let users = find_users_by_ids_handler(&database, FindUsersByIdsQuery { ids: vec![] })
        .await
        .unwrap();

    assert_eq!(users, vec![]);
}
