use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, UserId};
use kernel::ports::CurrentUser;
use pretty_assertions::assert_eq;
use todos_domain::ports::acl::organization_access_acl::OrganizationAccess;
use uuid::Uuid;

use super::is_todo_org_member_policy::is_todo_org_member_check;
use super::resource_resolvers::TodoOrgContext;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const RESOURCE: TodoOrgContext = TodoOrgContext {
    organization_id: ORG,
};

/// Answers `is_member` with a fixed value and records every question it was asked.
#[derive(Default)]
struct RecordingAccess {
    is_member: bool,
    seen: Mutex<Vec<(UserId, OrganizationId)>>,
}

#[async_trait]
impl OrganizationAccess for RecordingAccess {
    async fn is_member(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((user_id, organization_id));
        Ok(self.is_member)
    }
}

fn caller() -> CurrentUser {
    CurrentUser {
        session_id: "s".to_owned(),
        user_id: USER,
    }
}

async fn ask(access: &Arc<RecordingAccess>) -> bool {
    is_todo_org_member_check(Arc::clone(access) as Arc<dyn OrganizationAccess>)
        .check(&caller(), &RESOURCE)
        .await
        .unwrap()
}

#[tokio::test]
async fn returns_true_when_the_organization_reports_the_caller_is_a_member() {
    let access = Arc::new(RecordingAccess {
        is_member: true,
        ..RecordingAccess::default()
    });

    assert_eq!(ask(&access).await, true);
}

#[tokio::test]
async fn returns_false_when_the_caller_is_not_a_member_of_the_todos_org() {
    let access = Arc::new(RecordingAccess::default());

    assert_eq!(ask(&access).await, false);
}

#[tokio::test]
async fn asks_about_the_caller_and_the_resources_org() {
    let access = Arc::new(RecordingAccess::default());

    ask(&access).await;

    assert_eq!(
        *access.seen.lock().unwrap_or_else(PoisonError::into_inner),
        vec![(USER, ORG)]
    );
}
