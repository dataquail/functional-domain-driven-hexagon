# Rule: server module layout (the Rust workspace)

**Scope:** `crates/` — read before adding or moving a crate, a file or a folder in the server.
**Backing ADRs:** 0002 (module layout), 0003 (aggregates/events), 0013 (HTTP endpoint files), 0020 (per-module DB schemas), 0022 (cross-module ports), 0023 (domain services / interface utils), 0024 (stereotype filenames), 0032 (module imports and exports), 0041 (the server in Rust), 0042 (its enforcement), 0043 (hosting).

The server is one Cargo workspace at the repository root. `cargo xtask arch` enforces everything
below from `crates/architecture.toml`; each rule's `message` says what to do. `crates/modules/README.md`
is the walkthrough for adding a module, and `role` (no HTTP) and `user` are the reference modules: copy their shape.

## The crates

| Crate                                       | What it is                                                                                                                                                            |
| ------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/libs/{cqrs,unit-of-work,authz}`     | the bus, the unit of work, the policy DSL — generic, naming no module, SQL or HTTP (they replace `@effect-server-utils/*`)                                            |
| `crates/libs/{cqrs-core,unit-of-work-core}` | the domain-safe halves: `Event`, `Defect`, `Failure`, `PersistenceUnavailable`, on serde + thiserror alone                                                            |
| `crates/kernel`                             | shared branded ids, the specification kit, the event vocabulary, `Action`/`Clock`/`Crypto`; bus alias, `Mailer` and authz host types behind its `application` feature |
| `crates/database`                           | the only crate naming the Postgres driver: client, row decoding, error vocabulary, `migrations/*.sql`, the migrator bin, the test database                            |
| `crates/contracts`                          | the Rust mirror of `packages/contracts`' wire types; golden tests pin it against the TS encoding                                                                      |
| `crates/platform-infra`                     | the shared infrastructure: config, `TransactionDriverLive`, outbox/delivery/queue, auth (cookie codec, `Caller`), mailers, HTTP helpers, tracing                      |
| `crates/modules/<module>/<tier>`            | a bounded context, one crate per tier (below)                                                                                                                         |
| `crates/app`                                | the composition root: every module once, the buses, the policy registry, the router (`build_application`)                                                             |
| `crates/platform-worker`                    | the production server: the Cloudflare Worker (`fetch`, `queue`, `scheduled`), wasm32 only                                                                             |
| `crates/test-support`                       | the test composition root: integration database, `ServerSuite`, the in-memory HTTP client, shared fakes                                                               |
| `crates/jobs`                               | cron jobs (session purge) over the database                                                                                                                           |
| `xtask`                                     | `cargo xtask arch`, `arch-probes`, `arch-facts`, `coverage`                                                                                                           |

Composition roots — the only places a bus, the unit of work or a `*Live` adapter is built — are
`app`, `platform-worker` and `test-support` (`bus-factories-at-composition-roots`, `lives-only-at-composition-roots`).

## A module's crates (`crates/modules/<module>/`, package `<module>-<tier>`)

- `domain/` — the pure core. One folder per aggregate (`src/<subdomain>/`), and ADR-0024's dotted stereotypes become **folder = concept, file = stereotype**:
  - `root.rs` (`pub struct <Subdomain>Root`, dumb data, named for its folder) and `root_ops.rs` — free functions taking the root by reference plus inputs (time and randomness passed in, never read) and returning `Result<Outcome, DomainError>`; consumers `use …::todo::root_ops;` and call `root_ops::create(..)`. Only command handlers (and the repository fake) may call root ops.
  - `errors.rs`, `events.rs` (+ `events_test.rs` pinning each event's JSON: the outbox stores it), `id.rs`, `specification.rs`, `<name>_value_object.rs`, `<name>_entity.rs`, `<name>_ops.rs` for a constituent (domain-private).
  - `domain_services/<name>/domain_service.rs` — logic no single aggregate owns (ADR-0023); randomness never lives here.
  - `ports/{repositories,clients,acl}/<base>_{repository,client,acl}.rs` — object-safe `#[async_trait]` traits (`Send + Sync + 'static`), types only, each fallible method returning `Result<T, Failure<E>>`. The tier decides the adapter and the anti-corruption obligation (ADR-0022).
  - No `unwrap`/`expect`/`panic!`/indexing, no `async` outside ports, no ambient I/O; depends on `kernel` (without `application`) and pure externals only.
- `application/` — the use cases, each a folder:
  - `commands/<verb_noun>/{mod.rs, command.rs, handler.rs, handler_test.rs}` — `command.rs` declares the message (`impl Message { type Side = Write; … }`), its failure enum (`#[serde(tag = "_tag")]`) and `Sample`s; `handler.rs` exports exactly one `pub fn <verb_noun>_handler` with `#[tracing::instrument(name = "<verbNoun>Handler", skip_all)]` and wraps its body in `.with_unit_of_work(..)`. No `database` in a command.
  - `queries/<name>/{query.rs | policy_query.rs, handler.rs, handler_integration_test.rs}` — reads SQL directly through `database` into a view the query owns, never through a repository or a root; from its domain it may name branded ids and ACL ports only. A `policy_query.rs` is published so other modules' authorization can ask it; consumers reach it only through their own ACL adapter.
  - `event_handlers/<name>/` (+ `triggers/`), same shape as a command; `sagas/<name>/saga.rs` — bus-only process managers (none today; `SagaRunner` needs a spawner seam before it can run in the Worker).
  - `policies/` — `policies.rs`, `resource_resolvers.rs`, `is_*_policy.rs`; read models only, never a root, repository or specification.
  - Every message is named in its tier's `command_group!` / `query_group!` (`messages-belong-to-a-group`).
- `infrastructure/` — driven adapters, private to the module: `repositories/<base>/{repository_live, repository_fake, mapper, repository_live_integration_test}.rs` (dumb persistence: SQL through `database`, specs through `platform_infra::database::criteria_to_where`, errors through `database::translate_database_errors`), `clients/<base>/{client_live, client_fake, client_live_test}.rs` (third parties, over `platform-infra`'s `HttpClient` port — never an HTTP client of their own), `acl/<base>/{acl_live, acl_fake, acl_live_test}.rs` (the only place, besides `interface/src/events/`, that names the `-imports` crate).
- `interface/` — inbound adapters: `http/<endpoint>/{endpoint.rs, endpoint_integration_test.rs}` plus `http/endpoint_groups.rs` (`<module>_routes<S>`), `http/<name>_util.rs` (+ test; protocol helpers, leaves), `events/<publisher>/event_adapter.rs` (+ test). Endpoint extractors in order `Caller`, `Path`, `Query`, `State`, `Payload`; map each expected error to its contract error with `HttpFailure::declared`.
- `module/` — wiring, no axum: `module.rs` (`<Module>Module::new(runtime, &PeerModule, …)` builds Lives and dispatchers and subscribes event handlers), `command_handlers.rs`, `query_handlers.rs`, `event_span_attributes.rs`, `platform.rs` (`pub use` only — what `app` names; never an adapter except a client live/fake pair).
- `exports/` — the peer surface, only if a peer consumes it: `pub mod <module>[_<consumer>]_access_{queries,commands,domain_events,errors}`, each a `subset!` of the group (the DI half) and the vocabulary a peer names. Depended on only by other modules' `-imports`.
- `imports/` — the only crate naming other modules' `-exports`; depended on only by its own `infrastructure` (ACL adapters) and `interface` (event adapters).

A module provides the modules it reaches by taking their `-module` record as a constructor argument;
`app`'s `Modules::get_or_build` memoizes so a module reached from several places is one instance.
Cargo refuses crate cycles, so a real cross-module cycle does not compile.

## Persistence boundary

Each module owns the Postgres schema named for it (`user`, `organization`, `todos`, `wallet`,
`auth`, `billing`) plus `platform` for cross-cutting tables (role's data is `platform.roles`, the
one entry in `[schema_by_module]`). Application SQL addresses tables as `"user".users`,
`todos.todos`, …; cross-schema SQL in a module is refused by `no-cross-schema-sql`. Adding a module
means a `crates/database/migrations/NNNN_create_schema_<name>.sql` and the schema in `MODULE_SCHEMAS`.
