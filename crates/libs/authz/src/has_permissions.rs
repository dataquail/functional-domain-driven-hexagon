use std::convert::Infallible;
use std::fmt;
use std::sync::Arc;

use tracing::Instrument;

use crate::config::{AuthzConfig, ScopedResource, UnscopedResource};
use crate::registry::{PolicyRegistry, ResolveError, ResourceResolverRegistry};

/// The registries are wired wrong for this call: a wiring bug, not something a caller handles.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Misconfigured(pub String);

/// Why a permission check did not pass. `M` is the resource-missing type: `Infallible` for an
/// unscoped resource, so its call sites have no unreachable branch to defend.
pub enum AuthzError<C: AuthzConfig, M> {
    Denied(C::Denied),
    CheckFailure(C::CheckFailure),
    ResourceMissing(M),
    Misconfigured(Misconfigured),
}

impl<C: AuthzConfig, M: fmt::Debug> fmt::Debug for AuthzError<C, M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Denied(denied) => f.debug_tuple("Denied").field(denied).finish(),
            Self::CheckFailure(failure) => f.debug_tuple("CheckFailure").field(failure).finish(),
            Self::ResourceMissing(missing) => {
                f.debug_tuple("ResourceMissing").field(missing).finish()
            }
            Self::Misconfigured(wrong) => f.debug_tuple("Misconfigured").field(wrong).finish(),
        }
    }
}

pub type UnscopedAuthzError<C> = AuthzError<C, Infallible>;
pub type ScopedAuthzError<C> = AuthzError<C, <C as AuthzConfig>::ResourceMissing>;

/// The one thing an inbound adapter calls. A check returning false becomes the host's denial.
pub struct HasPermissions<C: AuthzConfig> {
    policies: Arc<PolicyRegistry<C>>,
    resolvers: Arc<ResourceResolverRegistry<C>>,
}

impl<C: AuthzConfig> Clone for HasPermissions<C> {
    fn clone(&self) -> Self {
        Self {
            policies: Arc::clone(&self.policies),
            resolvers: Arc::clone(&self.resolvers),
        }
    }
}

fn span(resource: &str, action: &impl fmt::Display) -> tracing::Span {
    tracing::info_span!(
        "authz.hasPermissions",
        otel.name = %format!("authz.hasPermissions.{resource}.{action}"),
    )
}

fn not_registered(kind: &str, resource: &str, action: &impl fmt::Display) -> Misconfigured {
    Misconfigured(format!(
        "PolicyRegistry: no {kind} policy registered for \"{resource}.{action}\""
    ))
}

impl<C: AuthzConfig> HasPermissions<C> {
    pub fn new(policies: PolicyRegistry<C>, resolvers: ResourceResolverRegistry<C>) -> Self {
        Self {
            policies: Arc::new(policies),
            resolvers: Arc::new(resolvers),
        }
    }

    /// Checks an action on an unscoped resource: no id, no resolver.
    pub async fn has_permissions<R: UnscopedResource>(
        &self,
        caller: &C::Caller,
        action: C::Action,
    ) -> Result<(), UnscopedAuthzError<C>> {
        async {
            let Some(Some(check)) = self.policies.get::<()>(R::NAME, action) else {
                return Err(AuthzError::Misconfigured(not_registered(
                    "unscoped",
                    R::NAME,
                    &action,
                )));
            };
            let allowed = check
                .check(caller, &())
                .await
                .map_err(AuthzError::CheckFailure)?;
            deny_unless::<C, Infallible>(allowed, R::NAME, &action)
        }
        .instrument(span(R::NAME, &action))
        .await
    }

    /// Checks an action on a scoped resource: loads it by id, then hands it to the check.
    pub async fn has_scoped_permissions<R: ScopedResource>(
        &self,
        caller: &C::Caller,
        action: C::Action,
        id: &R::Id,
    ) -> Result<(), ScopedAuthzError<C>> {
        async {
            let Some(Some(check)) = self.policies.get::<R::Loaded>(R::NAME, action) else {
                return Err(AuthzError::Misconfigured(not_registered(
                    "scoped",
                    R::NAME,
                    &action,
                )));
            };
            let Some(Some(resolver)) = self.resolvers.get::<R>() else {
                return Err(AuthzError::Misconfigured(Misconfigured(format!(
                    "ResourceResolverRegistry: no resolver registered for resource \"{}\"",
                    R::NAME
                ))));
            };
            let loaded = resolver.resolve(id).await.map_err(|error| match error {
                ResolveError::Missing(missing) => AuthzError::ResourceMissing(missing),
                ResolveError::Failure(failure) => AuthzError::CheckFailure(failure),
            })?;
            let allowed = check
                .check(caller, &loaded)
                .await
                .map_err(AuthzError::CheckFailure)?;
            deny_unless::<C, C::ResourceMissing>(allowed, R::NAME, &action)
        }
        .instrument(span(R::NAME, &action))
        .await
    }
}

fn deny_unless<C: AuthzConfig, M>(
    allowed: bool,
    resource: &str,
    action: &C::Action,
) -> Result<(), AuthzError<C, M>> {
    if allowed {
        Ok(())
    } else {
        Err(AuthzError::Denied(C::forbidden(format!(
            "Not permitted: {resource}.{action}"
        ))))
    }
}
