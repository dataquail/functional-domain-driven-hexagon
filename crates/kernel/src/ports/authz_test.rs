use std::str::FromStr;

use authz::{
    AuthzError, HasPermissions, PolicyContribution, PolicyRegistry, Resource,
    ResourceResolverRegistry, UnscopedResource, caller_check,
};

use crate::ddd::UserId;
use crate::ports::{Action, AppAuthz, CurrentUser, Forbidden};

struct Platform;

impl Resource for Platform {
    const NAME: &'static str = "Platform";
}

impl UnscopedResource for Platform {}

fn caller(id: &str) -> CurrentUser {
    CurrentUser {
        session_id: "test-session".to_owned(),
        user_id: UserId::from_str(id).unwrap(),
    }
}

const ADMIN: &str = "00000000-0000-0000-0000-000000000001";

fn has_permissions() -> HasPermissions<AppAuthz> {
    let admin_only = caller_check(|caller: &CurrentUser| {
        let allowed = caller.user_id.to_string() == ADMIN;
        Box::pin(async move { Ok(allowed) })
    })
    .for_resource::<()>();
    let contribution =
        PolicyContribution::<AppAuthz>::new().unscoped::<Platform>(Action::Update, admin_only);
    HasPermissions::new(
        PolicyRegistry::new([contribution]).unwrap(),
        ResourceResolverRegistry::new(),
    )
}

#[tokio::test]
async fn a_denial_is_the_hosts_forbidden_naming_resource_and_action() {
    let permissions = has_permissions();
    assert!(
        permissions
            .has_permissions::<Platform>(&caller(ADMIN), Action::Update)
            .await
            .is_ok()
    );
    let denied = permissions
        .has_permissions::<Platform>(
            &caller("00000000-0000-0000-0000-000000000002"),
            Action::Update,
        )
        .await;
    assert!(matches!(
        denied,
        Err(AuthzError::Denied(Forbidden { message })) if message == "Not permitted: Platform.update"
    ));
}
