use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};
use kernel::ports::CurrentUser;
use pretty_assertions::assert_eq;
use todos_domain::ports::acl::platform_roles_acl::PlatformRoles;
use uuid::Uuid;

use super::is_todo_super_admin_policy::is_todo_super_admin_check;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

/// Answers `is_super_admin` with a fixed value and records every user it was asked about.
#[derive(Default)]
struct RecordingRoles {
    is_super_admin: bool,
    seen: Mutex<Vec<UserId>>,
}

#[async_trait]
impl PlatformRoles for RecordingRoles {
    async fn is_super_admin(
        &self,
        user_id: UserId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(user_id);
        Ok(self.is_super_admin)
    }
}

async fn ask(roles: &Arc<RecordingRoles>) -> bool {
    let caller = CurrentUser {
        session_id: "s".to_owned(),
        user_id: USER,
    };
    is_todo_super_admin_check::<()>(Arc::clone(roles) as Arc<dyn PlatformRoles>)
        .check(&caller, &())
        .await
        .unwrap()
}

#[tokio::test]
async fn returns_true_when_the_role_module_reports_the_caller_is_a_super_admin() {
    let roles = Arc::new(RecordingRoles {
        is_super_admin: true,
        ..RecordingRoles::default()
    });

    assert_eq!(ask(&roles).await, true);
}

#[tokio::test]
async fn returns_false_for_an_ordinary_caller() {
    let roles = Arc::new(RecordingRoles::default());

    assert_eq!(ask(&roles).await, false);
}

#[tokio::test]
async fn asks_about_the_calling_user() {
    let roles = Arc::new(RecordingRoles::default());

    ask(&roles).await;

    assert_eq!(
        *roles.seen.lock().unwrap_or_else(PoisonError::into_inner),
        vec![USER]
    );
}
