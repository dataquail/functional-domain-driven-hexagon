use std::sync::Arc;

use pretty_assertions::assert_eq;

use crate::test_fixtures::{
    ALICE, Action, App, Documents, Forbidden, NotFound, Platform, ROOT, Unavailable, always,
    document_resolver, failing, is_admin, is_owner, store,
};
use crate::{
    AuthzError, DuplicatePolicy, DuplicateResolver, HasPermissions, PolicyContribution,
    PolicyRegistry, ResourceResolverRegistry, all_of, any_of,
};

fn has_permissions(contributions: Vec<PolicyContribution<App>>) -> HasPermissions<App> {
    let resolvers = ResourceResolverRegistry::new()
        .register::<Documents>(document_resolver(store()))
        .expect("one resolver");
    HasPermissions::new(
        PolicyRegistry::new(contributions).expect("no clash"),
        resolvers,
    )
}

fn document_policies() -> PolicyContribution<App> {
    PolicyContribution::new()
        .scoped::<Documents>(Action::View, any_of(vec![is_admin(), is_owner()]))
        .scoped::<Documents>(Action::Update, all_of(vec![is_owner(), is_admin()]))
}

fn denied<M>(result: Result<(), AuthzError<App, M>>) -> Option<Forbidden> {
    match result {
        Err(AuthzError::Denied(forbidden)) => Some(forbidden),
        _ => None,
    }
}

#[tokio::test]
async fn an_unscoped_resource_passes_when_its_check_does_and_never_consults_a_resolver() {
    let authz = HasPermissions::new(
        PolicyRegistry::new([
            PolicyContribution::new().unscoped::<Platform>(Action::Administer, is_admin())
        ])
        .expect("registry"),
        ResourceResolverRegistry::new(),
    );
    assert!(
        authz
            .has_permissions::<Platform>(&ROOT, Action::Administer)
            .await
            .is_ok()
    );
    assert_eq!(
        denied(
            authz
                .has_permissions::<Platform>(&ALICE, Action::Administer)
                .await
        ),
        Some(Forbidden("Not permitted: platform.administer".to_owned()))
    );
}

#[tokio::test]
async fn a_scoped_resource_is_resolved_and_handed_to_its_check() {
    let authz = has_permissions(vec![document_policies()]);
    assert!(
        authz
            .has_scoped_permissions::<Documents>(&ALICE, Action::View, &"doc-1")
            .await
            .is_ok()
    );
    assert_eq!(
        denied(
            authz
                .has_scoped_permissions::<Documents>(&ALICE, Action::View, &"doc-2")
                .await
        ),
        Some(Forbidden("Not permitted: document.view".to_owned()))
    );
}

#[tokio::test]
async fn a_composed_and_policy_denies_as_soon_as_one_check_fails() {
    let authz = has_permissions(vec![document_policies()]);
    let result = authz
        .has_scoped_permissions::<Documents>(&ALICE, Action::Update, &"doc-1")
        .await;
    assert!(denied(result).is_some());
}

#[tokio::test]
async fn the_resolvers_absence_signal_propagates_as_resource_missing() {
    let authz = has_permissions(vec![document_policies()]);
    let result = authz
        .has_scoped_permissions::<Documents>(&ROOT, Action::View, &"doc-404")
        .await;
    assert!(matches!(result, Err(AuthzError::ResourceMissing(NotFound))));
}

#[tokio::test]
async fn a_store_failure_in_the_resolver_or_the_check_propagates_as_a_check_failure() {
    let authz = has_permissions(vec![
        document_policies(),
        PolicyContribution::new()
            .unscoped::<Platform>(Action::View, failing())
            .unscoped::<Platform>(Action::Update, always(true)),
    ]);
    let from_resolver = authz
        .has_scoped_permissions::<Documents>(&ROOT, Action::View, &"doc-broken")
        .await;
    assert!(matches!(
        from_resolver,
        Err(AuthzError::CheckFailure(Unavailable))
    ));
    let from_check = authz.has_permissions::<Platform>(&ROOT, Action::View).await;
    assert!(matches!(
        from_check,
        Err(AuthzError::CheckFailure(Unavailable))
    ));
}

#[tokio::test]
async fn an_unregistered_policy_or_resolver_is_a_misconfiguration() {
    let authz = has_permissions(vec![document_policies()]);
    let no_policy = authz.has_permissions::<Platform>(&ROOT, Action::View).await;
    assert!(matches!(no_policy, Err(AuthzError::Misconfigured(_))));

    let no_resolver = HasPermissions::new(
        PolicyRegistry::new([document_policies()]).expect("registry"),
        ResourceResolverRegistry::new(),
    )
    .has_scoped_permissions::<Documents>(&ROOT, Action::View, &"doc-1")
    .await;
    assert!(matches!(no_resolver, Err(AuthzError::Misconfigured(_))));
}

#[test]
fn two_contributions_registering_the_same_pair_are_refused() {
    let clash = PolicyRegistry::new([
        document_policies(),
        PolicyContribution::new().scoped::<Documents>(Action::View, is_owner()),
    ])
    .err();
    assert_eq!(
        clash,
        Some(DuplicatePolicy {
            key: "document.view".to_owned()
        })
    );
}

#[test]
fn a_second_resolver_for_one_resource_is_refused() {
    let clash = ResourceResolverRegistry::<App>::new()
        .register::<Documents>(document_resolver(store()))
        .and_then(|registry| registry.register::<Documents>(document_resolver(store())))
        .err();
    assert_eq!(
        clash,
        Some(DuplicateResolver {
            resource: "document".to_owned()
        })
    );
}

#[tokio::test]
async fn a_contribution_closes_over_its_data_source() {
    let source = store();
    let readers = Arc::strong_count(&source);
    let resolvers = ResourceResolverRegistry::new()
        .register::<Documents>(document_resolver(Arc::clone(&source)))
        .expect("resolver");
    assert_eq!(Arc::strong_count(&source), readers + 1);
    let authz = HasPermissions::new(
        PolicyRegistry::new([document_policies()]).expect("registry"),
        resolvers,
    );
    assert!(
        authz
            .has_scoped_permissions::<Documents>(&ALICE, Action::View, &"doc-1")
            .await
            .is_ok()
    );
}
