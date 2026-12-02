# `app`

The composition root (= `application-modules.ts` + `cqrs-runtime.ts`): every module, once, the
buses over their tables, the policy registry and the router. Platforms (`platform-native`, the
Worker) and `test-support` call `build_application` with an `ApplicationEnvironment`.

```rust
let environment = ApplicationEnvironment::new(database, authenticator, config); // LogMailer, SystemClock, SystemCrypto, in-process queue
let Application { router, command_bus, query_bus, runtime } = build_application(environment)?;
```

| Field of `ApplicationEnvironment` | What a root picks                                                |
| --------------------------------- | ---------------------------------------------------------------- |
| `database`                        | the pool (direct, or behind Hyperdrive)                          |
| `authenticator`                   | cookie/bearer in production, `FakeAuthenticator` in tests        |
| `config`                          | `Config::from_env()`, or `Config::for_tests()`                   |
| `mailer`                          | `LogMailer` by default; the platform's transport in production   |
| `clock`, `crypto`                 | `SystemClock` / `SystemCrypto`, or `FixedClock` / `CryptoFake`   |
| `queue`                           | `EventQueue::InProcess`, or a platform queue (Cloudflare Queues) |
| `adapters`                        | third-party seams (`BillingGateway` joins here); empty today     |

## Order of assembly

1. Every module's `event_span_attributes` are merged and the `CqrsRuntime` is built (durable unit
   of work, the one event bus, the outbox).
2. Each entry of `APPLICATION_MODULES` (`src/modules/mod.rs`) assembles its module. A module
   subscribes its event handlers in its constructor, so every subscription exists before the
   first dispatch.
3. The command and query buses merge the tables the modules route, each with `declared_in` for
   the groups that route them: a declared tag with no handler, or one tag routed twice, fails
   assembly (`AssemblyError::Wiring`). A policy-query group (role's `FindUserRolesQuery`) is
   neither merged nor declared: its consumers' ACL adapters resolve the module's dispatcher
   directly.
4. The `PolicyRegistry` folds the modules' contributions and the router mounts every module's
   routes under `api_router` (unknown route or method → empty 404).

## The policy hook

A module that owns resources fills two fields of its `ModuleParts`:

```rust
ModuleParts {
    policies: vec![organization.policies()],                                  // PolicyContribution<AppAuthz>
    resolvers: vec![resolver::<OrganizationResource>(organization.resolver())], // one per scoped resource
    ..ModuleParts::default()
}
```

`permissions()` folds every module's `policies` into one `PolicyRegistry` and applies every
`ResolverRegistration` to one `ResourceResolverRegistry`. A `ResolverRegistration` is a boxed
`FnOnce(ResourceResolverRegistry<AppAuthz>) -> Result<…, DuplicateResolver>`, built by
`resolver::<R>`, so it keeps `R`'s type until the registry erases it. A policy registered twice for
one resource and action, or a resource resolved twice, fails assembly with
`AssemblyError::Policies`. A module without resources writes neither field.

## Configuration

A module never reads `Config`. Its file in `src/modules/` takes the fields it needs from
`Modules::config` and passes plain values; organization, for example, gets
`app_url: modules.config.app_url.clone()`. The mailer is `Modules::mailer`.

## Memoization

A module may be reached by several others, and must still be one instance (Effect's layer
memoization). `Modules::get_or_build::<M>(build)` caches each module by type for the duration of
one assembly; `build` runs without the cache borrowed, so a constructor may ask for the modules it
reaches:

```rust
pub(crate) fn organization(modules: &Modules<'_>) -> Rc<OrganizationModule> {
    modules.get_or_build(|modules| OrganizationModule::new(modules.runtime, &role(modules)))
}
```

Cargo's crate graph forbids `-module` cycles, so assembly cannot recurse forever. Pinned by
`memo_test.rs`; the assembled routing tables by `application_test.rs`.

## Adding a module

One file, `src/modules/<module>.rs` (an accessor, `assemble`, and `ENTRY`), a `mod <module>;`
line and one line in `APPLICATION_MODULES`, plus the `-module` dependency in `Cargo.toml`. See
`crates/modules/README.md`.
