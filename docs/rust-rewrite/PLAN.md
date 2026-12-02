# Rewriting `@org/server` in Rust — the plan every worker follows

Status: **complete** (2026-12-02). Kept as the historical plan the rewrite was carried out
against; it is not maintained. The decisions that outlived it are ADR-0041 (the rewrite and its
cutover), ADR-0042 (enforcement) and ADR-0043 (hosting), the crates' READMEs, and the
working-memory digests in `.claude/rules/`. Paths below that name `packages/server`,
`packages/jobs` or `packages/database` describe the tree before cutover deleted them; `pup.ron`
was never written (ADR-0042).

## Scope

"The server portion" is `@org/server`, `@org/jobs` (the session-purge job) and the server half of
`@org/database` (client kernel, row decoding, migrations, migrator). Everything else stays
TypeScript: `web`, `components`, `contracts` (the TS clients keep consuming it), `cli`, `mcp`,
`api-client`, `identity`, `acceptance`, `infra`, `test-drivers`.

**The HTTP wire is the contract and must not change.** Paths, methods, status codes, JSON bodies
(including the `{"_tag": "...", "message": ...}` error shape), cookies (names, attributes, the
`<id>.<base64url HMAC-SHA256>` signed value), redirects and `Authorization: Bearer pat_…` all stay
byte-compatible with what `packages/contracts` declares, so web, cli, mcp and the acceptance suite
work unchanged against the Rust server. The TS server in `packages/server` stays untouched as the
reference implementation until the cutover phase deletes it. When in doubt about behaviour, read
the TS source and its tests: they are the spec.

## Toolchain

- Rust stable, pinned in `rust-toolchain.toml` (installed via Homebrew rustup). Workers must put it
  on PATH: `export PATH=/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH`.
- `#![forbid(unsafe_code)]` everywhere: `[workspace.lints.rust] unsafe_code = "forbid"`, every
  member has `[lints] workspace = true`, and the architecture check refuses a crate root without
  `#![forbid(unsafe_code)]`. Never `unsafe`, not even in tests or xtask.
- Postgres for integration tests: the repo's docker Postgres (`docker-compose.yml`), via
  `DATABASE_URL_TEST` (database name must contain `test`). Use a database name of your own
  (e.g. `rust_<crate>_test`) so parallel workers do not truncate each other's tables.

## Workspace layout

One Cargo workspace at the repo root (`Cargo.toml`, `members` are globs so new crates never edit
it). Package names are kebab-case, lib names snake_case.

```
Cargo.toml                       # workspace: members globs, [workspace.dependencies], [workspace.lints]
rust-toolchain.toml
deny.toml                        # cargo-deny: bans (crate-level who-may-depend-on-whom), licenses, advisories
pup.ron                          # cargo-pup: module-path rules inside crates (or the fallback, see Architecture)
crates/
  architecture.toml              # the Rust-side manifest the xtask reads (layout, parity, naming, crate edges)
  libs/
    cqrs/                        # = @effect-server-utils/cqrs: Command/Query/Event, buses, middleware, groups, subsets, boot checks
    unit-of-work/                # = @effect-server-utils/unit-of-work: TransactionDriver, with_unit_of_work, savepoints, DeferralSink, testing pass-through
    authz/                       # = @effect-server-utils/authz: Check/ResourceCheck/CallerCheck/Resolver, PolicyRegistry
  database/                      # = @org/database (server half): pg client, Database::rows/maybe_row/row/exec, error vocabulary, migrations/*.sql, migrator bin
  contracts/                     # Rust mirror of packages/contracts wire types (serde), error wire encoding, ids
  kernel/                        # = server globals/application: shared ids, specification kit, DomainEvent vocabulary, actions, ports (event bus alias, mailer port, clock/random ports)
  platform-infra/                # = server globals/infrastructure: TransactionDriverLive, outbox/delivery/queue Lives, auth (cookie codec, middleware, authz config), mailer Lives, tracing, http framework helpers, config
  modules/<module>/
    domain/                      # crate <module>-domain
    application/                 # crate <module>-application: commands/, queries/, event_handlers/, sagas/, policies/
    infrastructure/              # crate <module>-infrastructure: repositories/, clients/, acl/
    interface/                   # crate <module>-interface: http/, cli/, events/
    imports/                     # crate <module>-imports: the ONLY crate naming other modules' exports (only if the module has peers)
    exports/                     # crate <module>-exports: the peer surface (only if a peer consumes it)
    module/                      # crate <module>-module: wiring (= <feature>.module.ts), command/query handler registration, platform surface, event span attributes
  app/                           # crate app: composition of all modules (= application-modules.ts + cqrs-runtime.ts)
  platform-worker/               # cdylib, the production server: a Cloudflare Worker via workers-rs (= platform/worker/main.ts, ADR-0043): fetch, queue consumer, crons (outbox sweep, session purge)
  test-support/                  # = server test-utils: test database, describe_server/describe_integration equivalents, fakes shared across modules
  jobs/                          # = @org/jobs: purge_expired_sessions
xtask/                           # cargo xtask arch | arch-probes | ... (architecture checks the crate graph cannot express)
```

### Crate dependency rules (the compiler enforces these by construction; cargo-deny and the xtask double-check)

- `<m>-domain` → `kernel` only (+ allowlisted pure externals: `serde`, `thiserror`, `uuid`, `time`/`chrono`, `async-trait` for port traits). Never `database`, `cqrs`, `unit-of-work`, `tokio`, `axum`, `tokio-postgres`.
- `<m>-application` → own domain, `kernel`, `cqrs`, `unit-of-work`, `authz`, `database` (queries only — enforced inside the crate, see Architecture).
- `<m>-infrastructure` → own domain, own application (only for ACL adapters dispatching own messages, if needed), `kernel`, `database`, `cqrs`, `<m>-imports`, third-party SDK crates for its clients.
- `<m>-interface` → own application, own domain (errors/ids only), `contracts`, `platform-infra` (http helpers, CurrentUser), `cqrs`, `authz`, `<m>-imports` (events adapters only).
- `<m>-exports` → own application and domain (to name the published messages/events/errors). Depended on only by other modules' `-imports` crates.
- `<m>-imports` → other modules' `-exports`. Depended on only by its own module's `infrastructure` and `interface`.
- `<m>-module` → own crates + other modules' `-module` crates (it provides them, ADR-0032). Depended on by `app`, other `-module` crates, `test-support`.
- `app` → every `-module`, `platform-infra`, `cqrs`, `unit-of-work`. `platform-worker` → `app`, `platform-infra`, `jobs`, `database`, `cqrs`. These are the composition roots (with `test-support`); bus factories are callable only there.
- `tokio-postgres`/`deadpool-postgres` only in `database`. `axum` only in `<m>-interface`, `platform-infra`, `app`, `platform-worker`, `test-support`. `reqwest` only in `platform-infra`, behind its `HttpClient` port (fetch in the Worker); an infrastructure client is written over the port.

## Translating the stereotypes

Rust module names cannot contain dots, so ADR-0024's dot-delimited stereotypes become **folder =
concept, file = stereotype**:

| TS (ADR-0024)                                                                                                    | Rust                                                                                                                                                                                   |
| ---------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------- | ------------ | --------------------------- |
| `domain/todo/todo.root.ts` (`TodoRoot`)                                                                          | `domain/src/todo/root.rs` (`pub struct TodoRoot`)                                                                                                                                      |
| `todo.root-ops.ts` (`TodoRootOps`)                                                                               | `domain/src/todo/root_ops.rs` — free functions; consumers `use …::todo::root_ops;` and call `root_ops::create(..)`                                                                     |
| `*.root.test.ts`                                                                                                 | `domain/src/todo/root_ops_test.rs` (sibling, `#[cfg(test)] mod root_ops_test;` in `mod.rs`)                                                                                            |
| `todo.events.ts`, `todo.errors.ts`, `todo.id.ts`, `*.value-object.ts`, `*.entity.ts`, `*.specification.ts`       | `events.rs`, `errors.rs`, `id.rs`, `<name>_value_object.rs`, `<name>_entity.rs`, `specification.rs`                                                                                    |
| `domain/ports/repositories/todo.repository.ts`                                                                   | `domain/src/ports/repositories/todo_repository.rs` (trait `TodoRepository`)                                                                                                            |
| `domain/ports/acl/x.acl.ts`, `ports/clients/x.client.ts`                                                         | `ports/acl/x_acl.rs`, `ports/clients/x_client.rs`                                                                                                                                      |
| `*.domain-service.ts`                                                                                            | `domain/src/domain_services/<name>/domain_service.rs` + `domain_service_test.rs`                                                                                                       |
| `commands/create-todo.command.ts` + `.handler.ts` + `.handler.test.ts`                                           | `application/src/commands/create_todo/{mod.rs, command.rs, handler.rs, handler_test.rs}`                                                                                               |
| `queries/list-todos.query.ts` + `.handler.ts` + `.handler.integration.test.ts`                                   | `application/src/queries/list_todos/{mod.rs, query.rs, handler.rs, handler_integration_test.rs}`; a policy query uses `policy_query.rs` instead of `query.rs`                          |
| `policies/*.policies.ts`, `is-*.policy.ts`, resolvers                                                            | `application/src/policies/{policies.rs, resource_resolvers.rs, is_org_member_policy.rs …}`                                                                                             |
| `infrastructure/repositories/todo.{repository-live,repository-fake,mapper}.ts` + live integration test           | `infrastructure/src/repositories/todo/{mod.rs, repository_live.rs, repository_fake.rs, mapper.rs, repository_live_integration_test.rs}` (+ `repository_fake_test.rs` where TS has one) |
| `infrastructure/acl/x.acl-{live,fake}.ts` + `-live.test.ts`                                                      | `infrastructure/src/acl/x/{acl_live.rs, acl_fake.rs, acl_live_test.rs}`                                                                                                                |
| `infrastructure/clients/x.client-{live,fake}.ts`                                                                 | `infrastructure/src/clients/x/{client_live.rs, client_fake.rs, client_live_test.rs}`                                                                                                   |
| `interface/http/create-todo.endpoint.ts` + `.endpoint.integration.test.ts`                                       | `interface/src/http/create_todo/{mod.rs, endpoint.rs, endpoint_integration_test.rs}`                                                                                                   |
| `interface/http/*.util.ts` + test                                                                                | `interface/src/http/<name>_util.rs` + `<name>_util_test.rs`                                                                                                                            |
| `interface/events/organization.event-adapter.ts` + test                                                          | `interface/src/events/organization/{event_adapter.rs, event_adapter_test.rs}`                                                                                                          |
| `<feature>.endpoint-groups.ts`                                                                                   | `interface/src/http/endpoint_groups.rs` (builds the module's axum `Router` + route table)                                                                                              |
| `<feature>.module.ts`, `.command-handlers.ts`, `.query-handlers.ts`, `.platform.ts`, `.event-span-attributes.ts` | `module/src/{module.rs, command_handlers.rs, query_handlers.rs, platform.rs, event_span_attributes.rs}`                                                                                |
| `<feature>.exports.ts` (`roleAccessQueries` …)                                                                   | `exports/src/lib.rs` with `pub mod role_access_queries { … }` etc. — one module per `<module>Access<Queries                                                                            | Commands | DomainEvents | Errors>` grant, snake_cased |
| `<feature>.imports.ts`                                                                                           | `imports/src/lib.rs`                                                                                                                                                                   |

Test kinds are told apart by file name, as in TS: `*_test.rs` is a unit/use-case test,
`*_integration_test.rs` needs Postgres. Suites: `cargo test --workspace -- --skip _integration_test`
(unit, no DB) and `cargo test --workspace -- _integration_test --test-threads=1` (integration;
the harness panics — hard-fails — when `DATABASE_URL_TEST` is unset or unreachable, never skips).

## Translating the Effect idioms

- **Functional core.** A root is a plain data struct (`#[derive(Debug, Clone, PartialEq)]`, no
  methods beyond derives/constructors of value objects). Ops are pure free functions in
  `root_ops.rs` taking the root by reference plus inputs (time and randomness passed in, never read)
  and returning `Result<Outcome, DomainError>` where `Outcome { root, events }`. No I/O, no async,
  no `unwrap`/`panic` in domain code. In the Worker a panic aborts the instance (ADR-0043), so the
  workspace denies `unwrap`/`expect`/`panic`/`unreachable`/indexing/string slicing, and the xtask's
  unsuppressible `*-no-panics` rules hold domain, application, infrastructure and interface code.
- **Errors** (`Schema.TaggedError`): one struct per error with `thiserror::Error`, carrying the same
  `_tag` name (`const TAG: &str`), grouped per op into enums. Contract errors live in `contracts`
  and serialize to the exact TS wire body. Endpoints map domain → contract errors explicitly (the
  `Effect.catchTag` equivalent is an exhaustive `match`).
- **Defects vs failures.** Expected failures are the typed `E`. Defects (Effect `die`) are a separate
  channel: the bus returns `Result<A, Failure<E>>` with `enum Failure<E> { Expected(E), Defect(Defect) }`
  (exact shape owned by the `cqrs` crate). HTTP turns a defect into a 500. Panics are bugs, never control flow.
- **Services/Layers.** Ports are object-safe traits (`#[async_trait]`, `Send + Sync`), held as
  `Arc<dyn Port>`. A Layer becomes a plain constructor function; `<Feature>Module` becomes a
  struct of the module's built parts (`layer`, `events`, `http`, `http_deps` equivalents) assembled
  by `module.rs`. A module provides the modules it reaches by calling their `-module` constructors;
  memoization (one instance when provided at several sites) is a small `Registry`/`OnceCell` memo
  owned by `app` — the `cqrs`/`app` worker designs it.
- **Ambient transaction.** The unit of work's transaction is ambient (task-local), so a policy/ACL
  query inside a command joins it automatically, as in TS. Nested `with_unit_of_work` = savepoint.
- **Typed bus.** `bus.execute(CreateTodoCommand { .. }).await` returns exactly the message's
  declared `Success`/`Failure`. A message type implements `Command`/`Query` (associated `Success`,
  `Failure`, `const TAG`), is serde-serializable (the `checkSerializable` test becomes a round-trip
  test helper in `cqrs::testing`), and is routed by tag. Middleware (tracing default, metrics,
  deadline) wraps dispatch and cannot change channels. Boot completeness: building a bus with
  `declared_in` groups fails with `UnroutableTags` / `DuplicateDispatchTag` / `MissingHandler`.
  `subset_of(group, [tags])` gives a peer a dispatcher over only its granted tags.
- **Event bus.** One bus; the subscription picks the consistency model: `subscribe` (in the
  publisher's transaction), `subscribe_after_commit` with a stable `name` (durable: outbox row in
  the publisher's tx, relayed after commit through `DomainEventQueue`, delivered once behind
  `platform.event_deliveries`), `stream` (post-commit, in-memory). Dispatch outside a unit of work
  is a defect (`EventDispatchedOutsideUnitOfWork`).
- **Spans.** `tracing` spans at bus/endpoint boundaries plus one per handler named exactly as the TS
  `Effect.fn` label (`createTodoHandler`, `TodosLive.create`). OTLP export only when `OTLP_URL` is set
  (in the Worker, OTLP/JSON over `fetch`, flushed under `waitUntil` per invocation); service name
  `effect-monorepo-server` kept.
- **SQL.** `tokio-postgres` (+ `deadpool-postgres` natively). Statements are explicit SQL strings
  with parameters, decoded explicitly into row structs (`Database::rows::<TodoRow>`…); a row that
  does not decode is a defect. Schema-qualified tables (`"user".users`), no cross-schema SQL in a
  module (the xtask enforces with the same `SCHEMA_BY_MODULE` table). `Effect.all` over statements
  stays sequential.
- **Config.** One typed `Config` struct read from env at the composition root (same variable names
  and defaults as `globals/infrastructure/config/env-vars.ts`); modules receive the fields they need.

## Third-party choices

`axum` + `tower` + `tokio` (HTTP), `tokio-postgres` + `deadpool-postgres` (Postgres),
`serde`/`serde_json`, `thiserror`, `uuid` (v4/v7 as TS uses), `time` (RFC 3339 as `Schema.DateTimeUtc`
encodes), `async-trait`, `tracing` + `tracing-subscriber` + `tracing-opentelemetry` + `opentelemetry-otlp`
(http-json), `hmac` + `sha2` + `subtle` + `base64` + `rand` (cookie codec, token hashing, PKCE),
`openidconnect` (OIDC RP, PKCE), an `HttpClient` port (reqwest with rustls natively, `worker::Fetch`
in the Worker) for Stripe REST (hand-rolled — four calls — plus Stripe-Signature HMAC verification
with 300 s tolerance), the mailpit HTTP API and the identity issuer, `cookie`, `worker` (workers-rs).
No `openssl`. Pin exact versions in `[workspace.dependencies]`.

## Architecture enforcement (translating goodbones)

| goodbones family                                                                                                                                            | Rust enforcement                                                                                                                                                                                                                                       |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `imports` between tiers/modules                                                                                                                             | the crate graph (compiler), double-checked by `cargo deny check bans` (`wrappers`) and the xtask's crate-edge table                                                                                                                                    |
| `imports` inside a crate (queries may not touch repositories; commands may not touch `database`; only `acl/` may use `-imports`; policies read models only) | cargo-pup `RestrictImports` rules in `pup.ron` (pinned nightly, own CI step). If cargo-pup cannot build against our dependency versions, fall back to the same rules as `archaven` tests on stable — the arch worker decides and records why in an ADR |
| `members` (banned calls/declarations)                                                                                                                       | `clippy.toml` `disallowed-methods`/`disallowed-types` (per crate where it differs) + cargo-pup function rules (`NoUnwrap`, `NoPanic` in domain)                                                                                                        |
| `structure` (layout, parity, naming)                                                                                                                        | `cargo xtask arch` reading `crates/architecture.toml`: closed set of file kinds per folder, required siblings (the parity table above), snake_case concept names, root concept naming, `#![forbid(unsafe_code)]` presence, no cross-schema SQL         |
| `surface` (what a file may export)                                                                                                                          | `cargo xtask arch` (syn-based) + cargo-pup struct rules: one `*Handler` per handler file, exports crates named `<module>_access_*`, ports export only traits/types                                                                                     |
| `graph` (cycles, orphans, reach)                                                                                                                            | cycles: Cargo refuses crate cycles; orphans: `cargo modules orphans` (or the xtask) ; reach: crate-edge table in the xtask                                                                                                                             |
| `deny` repo-wide                                                                                                                                            | `deny.toml` bans + the xtask's crate-edge table                                                                                                                                                                                                        |
| "every rule proves itself" (probes, `lint:rules`, `lint:edges`)                                                                                             | `cargo xtask arch-probes`: each rule carries a probe (a planted violation in a temp copy / fixture) that every tool must reject, plus allowed edges that must pass                                                                                     |

The goodbones manifest keeps governing the TS packages; `packages/server/architecture.yaml` and the
server/jobs entries in the root manifest are removed at cutover.

## Gates

`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test` (unit), integration suite against `DATABASE_URL_TEST`, `cargo deny check`,
`cargo xtask arch`, `cargo xtask arch-probes`, cargo-pup (or fallback). Wired into `pnpm check:all`
at cutover via a `check:rust` script.

## Phases

All done; each phase's outcome is recorded in the ADR named beside it.

0. (done, ADR-0041) Workspace skeleton, toolchain pin, lints, dependency pins, empty crates, `check:rust` script.
1. (done, ADR-0042) In parallel: (a) `cqrs`, `unit-of-work`, `authz` libs; (b) `database` (+ migrations as SQL, migrator) and `contracts`; (c) architecture enforcement tooling against fixtures.
2. (done) `kernel`, `platform-infra`, `test-support`, `app` skeleton, and the `role` + `user` modules as the reference implementation of every convention.
3. (done) Modules: `organization` and `auth` in parallel; then `todos`, `billing`, `wallet` in parallel.
4. (done, ADR-0041 "Cutover", ADR-0043) `platform-worker` + `jobs` (Phase 4a, done: `platform-native` deleted, the stack's server Worker is the Rust build), dev/acceptance integration (web reaches the Rust server), the architecture rules completed over the real tree, cutover (delete `packages/server`, `packages/jobs`, server half of `packages/database`; update CLAUDE.md, `.claude/rules/`, ADRs).
5. (done, ADR-0043) Deployment on Cloudflare Workers (`workers-rs`), or a recorded decision for an alternative.
