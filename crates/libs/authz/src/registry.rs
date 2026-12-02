use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use futures::future::BoxFuture;

use crate::check::{BoxCheck, CheckFor, UnscopedCheck};
use crate::config::{AuthzConfig, ScopedResource, UnscopedResource};

/// How a resolver fails: the resource is absent, or the store could not be read.
pub enum ResolveError<C: AuthzConfig> {
    Missing(C::ResourceMissing),
    Failure(C::CheckFailure),
}

impl<C: AuthzConfig> fmt::Debug for ResolveError<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(missing) => f.debug_tuple("Missing").field(missing).finish(),
            Self::Failure(failure) => f.debug_tuple("Failure").field(failure).finish(),
        }
    }
}

pub type ResolveResult<C, R> = Result<<R as ScopedResource>::Loaded, ResolveError<C>>;

/// Loads a scoped resource by id before its checks run.
pub trait Resolver<C: AuthzConfig, R: ScopedResource>: Send + Sync + 'static {
    fn resolve<'a>(&'a self, id: &'a R::Id) -> BoxFuture<'a, ResolveResult<C, R>>;
}

impl<C, R, F> Resolver<C, R> for F
where
    C: AuthzConfig,
    R: ScopedResource,
    F: for<'a> Fn(&'a R::Id) -> BoxFuture<'a, ResolveResult<C, R>> + Send + Sync + 'static,
{
    fn resolve<'a>(&'a self, id: &'a R::Id) -> BoxFuture<'a, ResolveResult<C, R>> {
        self(id)
    }
}

pub type BoxResolver<C, R> = Arc<dyn Resolver<C, R>>;

/// Boxes a closure as a resolver; the types are inferred from where it is used.
pub fn resolver_fn<C, R, F>(resolve: F) -> BoxResolver<C, R>
where
    C: AuthzConfig,
    R: ScopedResource,
    F: for<'a> Fn(&'a R::Id) -> BoxFuture<'a, ResolveResult<C, R>> + Send + Sync + 'static,
{
    Arc::new(resolve)
}

/// Two contributions register a check for the same `(resource, action)`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("PolicyRegistry: duplicate policy for \"{key}\"")]
pub struct DuplicatePolicy {
    pub key: String,
}

/// Two resolvers are registered for one resource.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("ResourceResolverRegistry: duplicate resolver for \"{resource}\"")]
pub struct DuplicateResolver {
    pub resource: String,
}

type Erased = Arc<dyn Any + Send + Sync>;

/// One module's checks, keyed by `(resource, action)` — a module fills in only the pairs it owns.
pub struct PolicyContribution<C: AuthzConfig> {
    entries: Vec<(&'static str, C::Action, Erased)>,
}

impl<C: AuthzConfig> Default for PolicyContribution<C> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<C: AuthzConfig> PolicyContribution<C> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn scoped<R: ScopedResource>(mut self, action: C::Action, check: CheckFor<C, R>) -> Self {
        self.entries.push((R::NAME, action, Arc::new(check)));
        self
    }

    pub fn unscoped<R: UnscopedResource>(
        mut self,
        action: C::Action,
        check: UnscopedCheck<C>,
    ) -> Self {
        self.entries.push((R::NAME, action, Arc::new(check)));
        self
    }
}

/// Which check answers for which `(resource, action)`, folded from every module's contribution.
pub struct PolicyRegistry<C: AuthzConfig> {
    checks: HashMap<(&'static str, C::Action), Erased>,
}

impl<C: AuthzConfig> PolicyRegistry<C> {
    pub fn new(
        contributions: impl IntoIterator<Item = PolicyContribution<C>>,
    ) -> Result<Self, DuplicatePolicy> {
        let mut checks = HashMap::new();
        for contribution in contributions {
            for (resource, action, check) in contribution.entries {
                if checks.insert((resource, action), check).is_some() {
                    return Err(DuplicatePolicy {
                        key: format!("{resource}.{action}"),
                    });
                }
            }
        }
        Ok(Self { checks })
    }

    pub(crate) fn get<L: Send + Sync + 'static>(
        &self,
        resource: &'static str,
        action: C::Action,
    ) -> Option<Option<BoxCheck<C, L>>> {
        self.checks
            .get(&(resource, action))
            .map(|erased| erased.downcast_ref::<BoxCheck<C, L>>().cloned())
    }
}

/// How each scoped resource is loaded.
pub struct ResourceResolverRegistry<C: AuthzConfig> {
    resolvers: HashMap<&'static str, Erased>,
    config: std::marker::PhantomData<fn() -> C>,
}

impl<C: AuthzConfig> Default for ResourceResolverRegistry<C> {
    fn default() -> Self {
        Self {
            resolvers: HashMap::new(),
            config: std::marker::PhantomData,
        }
    }
}

impl<C: AuthzConfig> ResourceResolverRegistry<C> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<R: ScopedResource>(
        mut self,
        resolver: BoxResolver<C, R>,
    ) -> Result<Self, DuplicateResolver> {
        if self.resolvers.insert(R::NAME, Arc::new(resolver)).is_some() {
            return Err(DuplicateResolver {
                resource: R::NAME.to_owned(),
            });
        }
        Ok(self)
    }

    pub(crate) fn get<R: ScopedResource>(&self) -> Option<Option<BoxResolver<C, R>>> {
        self.resolvers
            .get(R::NAME)
            .map(|erased| erased.downcast_ref::<BoxResolver<C, R>>().cloned())
    }
}
