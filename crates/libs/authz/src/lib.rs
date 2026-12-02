#![forbid(unsafe_code)]
//! Declarative authorization: checks registered against `(resource, action)` pairs, per-request
//! resource resolution, and composable check combinators. See `README.md`.

mod check;
mod config;
mod has_permissions;
mod registry;

pub use check::{
    BoxCheck, CallerCheck, Check, CheckFor, CheckResult, UnscopedCheck, all_of, any_of,
    caller_check, check_fn,
};
pub use config::{AuthzConfig, Resource, ScopedResource, UnscopedResource};
pub use has_permissions::{
    AuthzError, HasPermissions, Misconfigured, ScopedAuthzError, UnscopedAuthzError,
};
pub use registry::{
    BoxResolver, DuplicatePolicy, DuplicateResolver, PolicyContribution, PolicyRegistry,
    ResolveError, ResolveResult, Resolver, ResourceResolverRegistry, resolver_fn,
};

/// Re-exported so hosts can name the future type checks and resolvers return.
pub use futures::future::BoxFuture;

#[cfg(test)]
mod check_test;
#[cfg(test)]
mod has_permissions_test;
#[cfg(test)]
mod test_fixtures;
