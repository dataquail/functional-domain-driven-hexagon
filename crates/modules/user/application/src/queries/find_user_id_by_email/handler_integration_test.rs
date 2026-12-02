use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::macros::datetime;
use user_domain::ports::repositories::user_repository::UserRepository;
use user_domain::user::root_ops::{CreateInput, create};
use user_infrastructure::repositories::user::repository_live::UserRepositoryLive;
use uuid::Uuid;

use super::handler::find_user_id_by_email_handler;
use super::query::{FindUserIdByEmailQuery, UserIdByEmail};

const ADA: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

fn by_email(email: &str) -> FindUserIdByEmailQuery {
    FindUserIdByEmailQuery {
        email: email.to_owned(),
    }
}

#[tokio::test]
async fn answers_with_the_id_of_the_user_registered_under_that_email() {
    let database = integration_database(&["user.users"]).await;
    let ada = create(CreateInput {
        id: ADA,
        email: "ada@example.com".to_owned(),
        address: None,
        now: datetime!(2025-01-01 0:00 UTC),
    })
    .user;
    UserRepositoryLive::new(database.clone())
        .insert_one(&ada)
        .await
        .unwrap();

    let found = find_user_id_by_email_handler(&database, by_email("ada@example.com"))
        .await
        .unwrap();

    assert_eq!(found, UserIdByEmail(Some(ADA)));
}

#[tokio::test]
async fn answers_null_when_no_user_has_that_email() {
    let database = integration_database(&["user.users"]).await;

    let found = find_user_id_by_email_handler(&database, by_email("nobody@example.com"))
        .await
        .unwrap();

    assert_eq!(found, UserIdByEmail(None));
}
