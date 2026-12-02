# `authz`

The Rust counterpart of `@effect-server-utils/authz`. It depends on neither `cqrs` nor
`unit-of-work` and names no HTTP status, session type or action vocabulary.

## The host's config

A host implements `AuthzConfig` once: `Caller`, `CheckFailure` (e.g. `PersistenceUnavailable`),
`ResourceMissing` (e.g. `NotFound`), `Denied` (e.g. `Forbidden`) with `fn forbidden(message)`, and
`Action` — its own verb enum (`Copy + Eq + Hash + Display`). Resources are types: `Resource::NAME`,
plus `UnscopedResource` (checks see only the caller; no id) or `ScopedResource { Id, Loaded }`
(loaded by a resolver before its checks run).

## Checks and registries

`Check<C, R>` is a boolean predicate over `(caller, resource)` returning
`BoxFuture<Result<bool, C::CheckFailure>>`; closures implement it (`check_fn`), as do structs that
close over their data source (an ACL port), so every registered check is fully closed.
`caller_check(f).for_resource::<R>()` serves scoped and unscoped resources alike. `any_of` (OR,
false when empty) and `all_of` (AND, true when empty) short-circuit.

A module builds a `PolicyContribution` — `.scoped::<Todo>(Action::Update, check)` /
`.unscoped::<Platform>(Action::Administer, check)` — typically in a function taking its ports. The
composition root folds them with `PolicyRegistry::new(contributions)` (`DuplicatePolicy` on a
clash) and registers loaders with `ResourceResolverRegistry::new().register::<Todo>(resolver)`
(`resolver_fn`; a resolver fails with `ResolveError::{Missing, Failure}`).

## Asking

`HasPermissions::new(policies, resolvers)`, then
`has_permissions::<Platform>(&caller, action)` → `Result<(), AuthzError<C, Infallible>>` or
`has_scoped_permissions::<Todo>(&caller, action, &id)` → `Result<(), AuthzError<C, C::ResourceMissing>>`.
`AuthzError` is `Denied(C::Denied)` ("Not permitted: <resource>.<action>"), `CheckFailure`,
`ResourceMissing` (uninhabited for unscoped resources) or `Misconfigured` (no policy / resolver
registered — a wiring bug the host maps to a 500). Each call opens an
`authz.hasPermissions.<resource>.<action>` span.
