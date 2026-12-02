use auth_domain::auth_identity::root::AuthIdentityRoot;
use auth_domain::auth_identity::specification::by_subject;
use auth_domain::ports::repositories::auth_identity_repository::AuthIdentityRepository;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::repository_fake::AuthIdentityRepositoryFake;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

fn identity() -> AuthIdentityRoot {
    AuthIdentityRoot {
        subject: "identity-sub-1".to_owned(),
        user_id: USER,
        provider: "better-auth".to_owned(),
    }
}

#[tokio::test]
async fn returns_the_seeded_identity_for_a_known_subject() {
    let repo = AuthIdentityRepositoryFake::with_identities([identity()]);

    assert_eq!(
        repo.find_one(&by_subject("identity-sub-1")).await.unwrap(),
        Some(identity())
    );
}

#[tokio::test]
async fn returns_null_for_an_unknown_subject_absence_is_not_an_error() {
    let repo = AuthIdentityRepositoryFake::new();

    assert_eq!(
        repo.find_one(&by_subject("missing-sub")).await.unwrap(),
        None
    );
}
