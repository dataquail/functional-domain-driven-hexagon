use std::sync::Arc;

use authz::{AuthzError, HasPermissions, PolicyRegistry, ResourceResolverRegistry};
use billing_infrastructure::acl::organization_access::acl_fake::OrganizationAccessFake;
use billing_infrastructure::acl::platform_roles::acl_fake::PlatformRolesFake;
use kernel::ddd::{OrganizationId, UserId};
use kernel::ports::{Action, AppAuthz, CurrentUser};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::policies::{BillingResource, billing_policies};
use super::resource_resolver::billing_resolver;

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const SUPER_ADMIN: UserId = UserId::new(Uuid::from_u128(0x5555_5555_5555_5555_5555_5555_5555_5555));
const ADMIN: UserId = UserId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const MEMBER: UserId = UserId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));
const OUTSIDER: UserId = UserId::new(Uuid::from_u128(0xcccc_cccc_cccc_cccc_cccc_cccc_cccc_cccc));

fn permissions() -> HasPermissions<AppAuthz> {
    HasPermissions::new(
        PolicyRegistry::new([billing_policies(
            Arc::new(PlatformRolesFake::with_super_admins([SUPER_ADMIN])),
            Arc::new(
                OrganizationAccessFake::new()
                    .with_member(ADMIN, ORG)
                    .with_admin(ADMIN, ORG)
                    .with_member(MEMBER, ORG),
            ),
        )])
        .unwrap(),
        ResourceResolverRegistry::new()
            .register::<BillingResource>(billing_resolver())
            .unwrap(),
    )
}

async fn may(user_id: UserId, action: Action) -> bool {
    let caller = CurrentUser {
        session_id: "session".to_owned(),
        user_id,
    };
    match permissions()
        .has_scoped_permissions::<BillingResource>(&caller, action, &ORG)
        .await
    {
        Ok(()) => true,
        Err(AuthzError::Denied(_)) => false,
        Err(other) => panic!("unexpected authorization failure: {other:?}"),
    }
}

#[tokio::test]
async fn read_admits_super_admins_and_members_and_refuses_outsiders() {
    assert_eq!(
        [
            may(SUPER_ADMIN, Action::Read).await,
            may(MEMBER, Action::Read).await,
            may(OUTSIDER, Action::Read).await,
        ],
        [true, true, false]
    );
}

#[tokio::test]
async fn update_admits_super_admins_and_org_admins_but_not_plain_members() {
    assert_eq!(
        [
            may(SUPER_ADMIN, Action::Update).await,
            may(ADMIN, Action::Update).await,
            may(MEMBER, Action::Update).await,
        ],
        [true, true, false]
    );
}
