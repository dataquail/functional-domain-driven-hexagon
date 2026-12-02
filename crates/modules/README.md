# Module crates

One folder per bounded context (= `packages/server/src/modules/<feature>/`), each a set of crates
named `<module>-<tier>`. `role` (no HTTP) and `user` are the reference modules: copy their shape.
`cargo xtask arch` enforces every rule below; its messages say what to do.

```
crates/modules/user/
├── domain/          user-domain: pure core, no runtime (kernel, cqrs-core, unit-of-work-core)
│   └── src/
│       ├── user/                    one folder per aggregate (= domain/<subdomain>/)
│       │   ├── root.rs              UserRoot: dumb data
│       │   ├── root_ops.rs          create / mark_deleted / update_address → Outcome { user, events }
│       │   ├── root_ops_test.rs
│       │   ├── errors.rs  events.rs  events_test.rs
│       │   ├── specification.rs     with_id / with_email (Spec::eq over a Field const)
│       │   ├── specification_test.rs
│       │   └── value_objects/address_value_object.rs (+ _test.rs)
│       └── ports/repositories/user_repository.rs   the trait; types only
├── application/     user-application: use cases
│   └── src/
│       ├── commands/mod.rs          command_group! { UserCommandGroup; UserCommandHandlers { … } }
│       ├── commands/create_user/    command.rs (message + failure enum + Samples), handler.rs, handler_test.rs
│       ├── queries/mod.rs           query_group! { UserQueryGroup; … }
│       └── queries/find_users/      query.rs (message + view), handler.rs (SQL via database), handler_integration_test.rs
├── infrastructure/  user-infrastructure: driven adapters
│   └── src/repositories/user/       repository_live.rs, repository_fake.rs, mapper.rs, + tests
├── interface/       user-interface: inbound adapters
│   └── src/http/
│       ├── endpoint_groups.rs       user_routes<S>(Router<S>): mounts each endpoint by its contract
│       └── create/                  endpoint.rs, endpoint_integration_test.rs
├── module/          user-module: wiring (no axum)
│   └── src/
│       ├── module.rs                UserModule { commands, queries } + UserModule::new(runtime, …)
│       ├── command_handlers.rs      user_commands(..) -> Dispatcher<UserCommandGroup> (+ span attributes)
│       ├── query_handlers.rs        user_queries(..) -> Dispatcher<UserQueryGroup>
│       ├── event_span_attributes.rs user_event_span_attributes()
│       ├── platform.rs              pub use only: what app names
│       └── command_handlers_test.rs / query_handlers_test.rs   check_serializable over each group
└── exports/         user-exports: the peer surface
    └── src/lib.rs                   pub mod user_access_commands { subset! { … } } …
```

## Adding a module

1. **Schema.** A migration `crates/database/migrations/NNNN_create_schema_<module>.sql`, and the
   schema in `MODULE_SCHEMAS`. Address tables as `<schema>.<table>`; never another module's.
2. **Domain.** One folder per aggregate. Ops are free functions returning
   `Result<Outcome, DomainError>`; no `unwrap`, `assert` or `async` outside ports. Events derive
   `Serialize`/`Deserialize` with `#[serde(tag = "_tag", rename = "<Name>", rename_all = "camelCase")]`
   and implement `kernel::ddd::Event`; pin the wire shape in `events_test.rs`.
3. **Ports and adapters.** A repository trait in `domain/src/ports/repositories/<base>_repository.rs`
   (vocabulary: `find_one`/`find_many`, `insert|update|delete|upsert_one|_many`) owes
   `infrastructure/src/repositories/<base>/{repository_live, repository_fake, repository_live_integration_test}.rs`.
   The live adapter compiles a spec with `platform_infra::database::criteria_to_where` and maps
   failures with `database::translate_database_errors` (`translate_persistence_unavailable` when a
   `DatabaseError` has a domain meaning).
4. **Commands.** `command.rs` declares the message (`impl Message { type Side = Write; … }`), its
   failure enum (`#[serde(tag = "_tag")]`, `From` the port errors and `PersistenceUnavailable`),
   and `Sample`s under `#[cfg(any(test, feature = "testing"))]`. `handler.rs` exports exactly one
   `pub fn <verb_noun>_handler`, takes its dependencies as `&dyn Port` / `&DomainEventBus` /
   `&UnitOfWork`, carries `#[tracing::instrument(name = "<verbNoun>Handler", skip_all)]`, and wraps
   its body in `.with_unit_of_work(unit_of_work)`. Test it with the module's fake,
   `RecordingEventBus` and `PassThroughUnitOfWork`.
5. **Queries.** Read SQL directly through `database` (never a repository) into a view the query
   owns; a query peers ask for authorization is `policy_query.rs`. Its parity test is
   `handler_integration_test.rs` over `test_support::integration::integration_database`.
6. **Interface.** One folder per endpoint. Extractors in order `Caller`, `Path`, `Query`, `State`,
   `Payload`; dispatch on the app-wide `CommandBus`/`QueryBus`; map each expected error to its
   contract error with `HttpFailure::declared`. `endpoint_groups.rs` exposes a generic
   `<module>_routes<S>` bounded on `FromRef`.
7. **Module.** `<Module>Module::new(runtime, …)` builds the Lives and the dispatchers; a module it
   reaches is a constructor argument (`&RoleModule`). Subscribe event handlers in the constructor.
   `platform.rs` re-exports the module, its groups, its event span attributes and its routes.
8. **Exports.** Only what a peer consumes: `pub mod <module>[_<consumer>]_access_{queries,commands,domain_events,errors}`,
   each holding a `subset!` of the group (the DI half) and the vocabulary a peer names.
9. **Compose.** In `crates/app`: `src/modules/<module>.rs` (accessor through
   `Modules::get_or_build`, `assemble`, `ENTRY`), a `mod` line and one line in
   `APPLICATION_MODULES`; add the `-module` dependency. `test-support` then serves it with no change.
   A module with resources fills `policies` and `resolvers` in its `ModuleParts` (`crates/app/README.md`).
10. **Gates.** `cargo xtask arch`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
    the unit suite (`cargo test --workspace -- --skip _integration_test`) and the integration suite.

## Conventions settled here

- Ids on the bus are `kernel::ddd::UserId`; at the HTTP edge they become `contracts::ids::*` by
  `into_uuid`.
- A message channel must implement `cqrs::testing::Sample`. A module crate cannot implement it for
  a kernel type (orphan rule), so a success that is a bare kernel id is a `#[serde(transparent)]`
  newtype the application owns (`CreatedUserId`, `UserIdByEmail`) — the wire is unchanged.
- Domain events can not implement `Sample` (domain does not name `cqrs`), so each event's JSON
  round-trip is pinned in its domain `events_test.rs`.
- Timestamps in a view are `OffsetDateTime` with `time::serde::rfc3339`; endpoints convert to
  `contracts::DateTimeUtc`.
- Test names read like the TypeScript `it(...)` descriptions, in snake case.
