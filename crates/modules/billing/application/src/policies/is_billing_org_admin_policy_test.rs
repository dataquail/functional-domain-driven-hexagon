use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use billing_domain::ports::acl::organization_access_acl::OrganizationAccess;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, UserId};
use kernel::ports::CurrentUser;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::is_billing_org_admin_policy::is_billing_org_admin_check;
use super::resource_resolver::BillingResourceContext;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

#[derive(Default)]
struct Access {
    is_member: bool,
    is_admin: bool,
    asked_admin: Mutex<Vec<(UserId, OrganizationId)>>,
}

#[async_trait]
impl OrganizationAccess for Access {
    async fn is_member(
        &self,
        _: UserId,
        _: OrganizationId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        Ok(self.is_member)
    }

    async fn is_admin(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        self.asked_admin
            .lock()
            .unwrap()
            .push((user_id, organization_id));
        Ok(self.is_admin)
    }
}

async fn check(access: Arc<Access>) -> bool {
    let caller = CurrentUser {
        session_id: "s".to_owned(),
        user_id: USER,
    };
    is_billing_org_admin_check(access)
        .check(
            &caller,
            &BillingResourceContext {
                organization_id: ORG,
            },
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn returns_true_when_the_caller_holds_billing_authority_for_the_org() {
    let access = Arc::new(Access {
        is_member: true,
        is_admin: true,
        ..Access::default()
    });

    assert!(check(access).await);
}

#[tokio::test]
async fn returns_false_for_a_plain_member_membership_alone_is_not_authority() {
    let access = Arc::new(Access {
        is_member: true,
        ..Access::default()
    });

    assert!(!check(access).await);
}

#[tokio::test]
async fn asks_about_the_caller_and_the_resources_org() {
    let access = Arc::new(Access {
        is_admin: true,
        ..Access::default()
    });

    check(Arc::clone(&access)).await;

    assert_eq!(*access.asked_admin.lock().unwrap(), vec![(USER, ORG)]);
}
