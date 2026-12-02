use auth_infrastructure::acl::platform_roles::acl_fake::PlatformRolesFake;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::handler::find_current_user_handler;
use super::query::{CurrentUserView, FindCurrentUserQuery};

const ADMIN: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const MEMBER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

async fn current_user(user_id: UserId) -> CurrentUserView {
    find_current_user_handler(
        &PlatformRolesFake::new([ADMIN]),
        FindCurrentUserQuery { user_id },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn reports_is_super_admin_for_a_user_holding_the_platform_role() {
    assert_eq!(
        current_user(ADMIN).await,
        CurrentUserView {
            user_id: ADMIN,
            is_super_admin: true
        }
    );
}

#[tokio::test]
async fn reports_is_super_admin_false_for_an_ordinary_user() {
    assert_eq!(
        current_user(MEMBER).await,
        CurrentUserView {
            user_id: MEMBER,
            is_super_admin: false
        }
    );
}
