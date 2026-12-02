use auth_domain::auth_identity::root::AuthIdentityRoot;
use auth_domain::auth_identity::specification::by_subject;
use auth_domain::ports::repositories::auth_identity_repository::AuthIdentityRepository;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use uuid::Uuid;

use super::repository_live::AuthIdentityRepositoryLive;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

fn identity(subject: &str) -> AuthIdentityRoot {
    AuthIdentityRoot {
        subject: subject.to_owned(),
        user_id: USER,
        provider: "better-auth".to_owned(),
    }
}

async fn repository() -> AuthIdentityRepositoryLive {
    let database = integration_database(&["auth.auth_identities", "user.users"]).await;
    seed_user(&database, USER.into_uuid(), "admin@example.com").await;
    AuthIdentityRepositoryLive::new(database)
}

#[tokio::test]
async fn find_one_by_subject_returns_the_seeded_identity() {
    let repo = repository().await;
    repo.insert_one(&identity("identity-sub-integration"))
        .await
        .unwrap();

    assert_eq!(
        repo.find_one(&by_subject("identity-sub-integration"))
            .await
            .unwrap(),
        Some(identity("identity-sub-integration"))
    );
}

#[tokio::test]
async fn insert_links_a_subject_to_a_user_retrievable_via_find_one_by_subject() {
    let repo = repository().await;

    repo.insert_one(&identity("jit-sub")).await.unwrap();

    assert_eq!(
        repo.find_one(&by_subject("jit-sub")).await.unwrap(),
        Some(identity("jit-sub"))
    );
}

#[tokio::test]
async fn find_one_returns_null_for_an_unknown_subject_absence_is_not_an_error() {
    let repo = repository().await;

    assert_eq!(
        repo.find_one(&by_subject("missing-sub")).await.unwrap(),
        None
    );
}
