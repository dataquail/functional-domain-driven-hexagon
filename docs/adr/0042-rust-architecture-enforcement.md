# ADR-0042: Architecture enforcement for the Rust workspace

- Status: Accepted
- Date: 2026-12-02

## Context and Problem Statement

The goodbones manifest (ADR-0027, ADR-0028, ADR-0031) governs the TypeScript server through its `imports`,
`importedBy`, `members`, `surface`, `structure`, `graph`, `deny` and `exports` families, the local `local/*` rules,
and two proof gates (`lint:rules`, `lint:edges`) that refuse a rule gone vacuous. The Rust rewrite (ADR-0041) moves
the server into a Cargo workspace. The crate graph enforces a lot by construction — a crate cannot name what it does
not depend on, and Cargo refuses cycles — but not the rest: which dependencies each crate kind may take, what each
folder admits, which siblings a file owes, names, what a file exports, what a tier may `use` inside one crate, and
cross-schema SQL. PLAN.md proposed cargo-deny for crate bans and DataDog's cargo-pup for intra-crate rules, with a
fallback if cargo-pup could not run here.

## Decision

Three tools, one policy file, one proof gate:

- **`crates/architecture.toml`** is the Rust manifest, read by `cargo xtask arch`. It is data: every rule has an
  `id`, a didactic `message` (what to do) and a `probe` it must refuse. 134 rules today, plus `[slack]`.
- **`cargo xtask arch`** (syn, walkdir, globset, toml, cargo_metadata) checks the real tree and prints
  `error[rule]: … --> file:line = help: message`, exiting non-zero. It compiles the manifest and runs every rule
  against its own probe in memory first; a rule that does not refuse its probe stops the run (anti-vacuity, as
  goodbones' loader does).
- **`deny.toml`** (cargo-deny 0.22) holds licences, advisories, sources and the crate-level bans.
- **`cargo xtask arch-probes`** is `lint:rules` + `lint:edges`: it plants every rule's probe in a fresh copy of
  `xtask/fixtures/workspace` (a fixture module `todos` with one of each stereotype, its peer `user`, stub crates for
  every workspace kind, and `vendor/` path stubs standing in for registry crates) and runs the whole pipeline — walk,
  `cargo metadata`, parse — asserting the rule fires; then a hand-written table of allowed cases, the gaps a weaker
  tool would leave, and cargo-deny's bans run against the same fixture with the real `deny.toml`. It also fails if
  the fixture baseline is not clean, or if any rule selects nothing in the fixture (goodbones' "vacant"). Today:
  **196 refused, 38 allowed**, 38 of them over a copy of the real tree.
- `pnpm lint:rust-architecture` = `cargo xtask arch && cargo deny --log-level error check`;
  `pnpm lint:rust-probes` = `cargo xtask arch-probes`; both are in `pnpm check:rust`.

### cargo-pup: not adopted; the intra-crate rules live in the xtask

cargo-pup 0.1.9 (released 2026-10-28) builds only on its pinned `nightly-2026-01-22` (rustc 1.95.0-nightly, with
`rustc-dev`). Installed and tried against a copy of this workspace:

1. **It refuses the workspace.** `cargo pup` → `error: rustc 1.95.0-nightly is not supported by the following
packages: app@0.0.0 requires rustc 1.100 …` — our `rust-version = "1.100"` (ADR-0041's pin). Passing
   `--ignore-rust-version` through is rejected by its argument forwarding. With `rust-version` lowered in a scratch
   copy, the pinned dependencies (axum, tokio, tokio-postgres, syn 3, opentelemetry-otlp, openidconnect, …) did
   build, so the blocker is our own MSRV: any 1.96–1.100 language or library feature a later phase uses would break
   the pup build unpredictably, and keeping pup working would mean keeping the workspace on a nightly a year older
   than its toolchain.
2. **It sees only `use` items.** Its `RestrictImports` rule matches `ItemKind::Use`. With
   `denied: ["::root_ops"]`, `use crate::domain::root_ops;` was refused but
   `pub fn f() -> u8 { crate::domain::root_ops::create() }` passed. A fully qualified path walks past it.
3. Its module matchers cannot capture `{module}`, so own-module rules would be one entry per module, and it compiles
   the whole workspace on every run.

So the intra-crate rules are `[[uses]]` rules in the xtask: every `use` leaf (groups, renames and globs expanded)
**and every qualified path** in expressions, types, patterns and parseable macro bodies, with `self::`/`super::`
made crate-absolute and `use` aliases expanded, matched against `::` globs with `{module}` captured from the file's
path. `arch-probes` pins the difference: "a query calls root ops by a fully qualified path, no use" is refused, as
are an alias (`use todos_domain as d; d::todo::root_ops::create()`), a glob import and a path inside `vec![…]`.
There is no `pup.ron`.

Limits of the syn reading, accepted: a macro body is read only when it parses as comma-separated expressions
(`vec!`, `format!`, `assert!`), so a custom DSL macro, `include!`, `#[path]` and proc-macro output are unseen; a
2018-style relative `use child::x` is not resolved (it can only name the file's own subtree); a method call on a
value of a denied type is not a path and is not seen — the `use` or path that produced the value is; `extern crate
x as y` is not tracked, and a `package =` rename of a workspace crate is refused outright
(`no-renamed-workspace-deps`) because it would change every path the rules read.

### cargo-deny: `wrappers` works for workspace crates, without globs

Verified on a scratch workspace: a `deny` entry with `wrappers` fires for workspace path crates both as the banned
crate (`sample-exports` taken by `sample-application`) and as the wrapper (`database` wrapping `tokio-postgres`).
It matches exact names only: `{ crate = "*-exports", wrappers = ["*-imports"] }` matched nothing and only warned
`unused-wrapper`. So `deny.toml` enumerates the seven planned modules (auth, billing, organization, role, todos,
user, wallet) for axum, reqwest and `<m>-exports`, and the generic rule — any module, captured — is the xtask's crate
kind table. `unused-wrapper` cannot be configured, and every not-yet-existing module crate produces one, so the
script runs cargo-deny at `--log-level error`. Path crates count only when they are workspace members, which is how
this check found a Phase-0 bug: the root `exclude = ["crates/libs", "crates/modules"]` also dropped the
`crates/libs/*` and `crates/modules/*/*` member globs (no cqrs, unit-of-work or authz in `cargo metadata`). The
members are now listed explicitly and `workspace-member` refuses any Cargo.toml under `crates/` that is not one.

### The domain-safe halves: cqrs-core, unit-of-work-core, and the kernel's `application` feature

ADR-0007 keeps the bus out of the domain while letting it name the event vocabulary; in TypeScript that was
`globals/application/ddd/` re-exporting the libraries' domain-safe modules. Here the split is in the crate graph:
`cqrs-core` and `unit-of-work-core` hold the Event trait, Defect, Failure and PersistenceUnavailable on std, serde and
thiserror alone (their kinds admit nothing else), and a module's domain may name them, never `cqrs` or `unit-of-work`.
The kernel's bus alias and authz host types sit behind its `application` feature, and `[[crate_feature]]
domain-kernel-without-application` refuses a domain crate that turns it on — explicitly or through the kernel's
default features, followed transitively through `[features]`.

### Allowances the libraries widened, with reasons

The first real crates asked for externals the Phase-1 allowlists did not grant; each was widened in its kind's
message rather than silently: database takes `bytes` (the driver's `ToSql` buffer) and `url` (parsing
`DATABASE_URL`); cqrs takes `opentelemetry` and `tracing-opentelemetry` to parent a dispatch span on the caller's
trace context, with the OTEL SDK and `tracing-subscriber` as dev-only; unit-of-work takes `uuid` for outbox envelope
ids. Crate roots include integration-test targets, so `crates/contracts/tests/golden.rs` carries
`#![forbid(unsafe_code)]` as well.

### goodbones → Rust

| goodbones family / rule group                                                                | Rust enforcement                                                                                                                                                                                                                                                                               |
| -------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `imports` between tiers and modules (allowlists, `{module}`, `reset`)                        | the crate graph + `[[crate]]` kinds (21): per-kind workspace/external/dev allowlists, deny-by-default, `{module}` captured; package named `{module}-<tier>`                                                                                                                                    |
| repository-lives reach `globals/infrastructure/database/*`                                   | `module-infrastructure` admits `platform-infra` (for `criteria_to_where`); the error translation moved to `database` (on `cqrs-core` + `unit-of-work-core`) so queries reach it without `platform-infra`; `lives-only-at-composition-roots` refuses `*_live` and `*Live` names from any module |
| `importedBy` (exports only by imports, module only by module/app, platform by roots)         | the dependent side's allowlist (deny-by-default) + `deny.toml` `wrappers` for the enumerated modules                                                                                                                                                                                           |
| `imports` inside a tier (queries-isolation, commands, sagas, policies, acl, events)          | `[[uses]]` (16): queries/policies read models only, commands/event handlers no `database`, sagas bus-only, `-imports` only in `acl/` and `events/`, endpoints reach use cases, subdomain isolation                                                                                             |
| `members` (repository vocabulary)                                                            | `[[surface]] trait-methods` (`repository-vocabulary`)                                                                                                                                                                                                                                          |
| `members` / clippy-level bans in domain                                                      | `[[members]]` (2): `domain-no-panics` (unwrap/expect/panic!/… outside tests, unsuppressible), `domain-is-synchronous`; plus `domain-no-ambient-io` in `[[uses]]`                                                                                                                               |
| `structure` layout (`children`, deny-by-default, container folders)                          | `[[folder]]` (39): closed file kinds and subfolders per folder, most literal pattern wins                                                                                                                                                                                                      |
| `structure` parity (`requires`, `requiresNot`)                                               | `[[requires]]` (18): PLAN's table, login/logout exemption with a header-comment token, port → adapter trios, every test has a subject                                                                                                                                                          |
| `structure` naming (`name: kebab-case`, `like: {subdomain}`)                                 | `[[naming]]` (2): snake_case folders/files; `todo/root.rs` declares `TodoRoot`                                                                                                                                                                                                                 |
| `surface` (one `*Handler`, peer-surface naming, ports declare no value, platform re-exports) | `[[surface]]` (5): one `pub fn {concept}_handler`, exports declare only `pub mod {module}_access_*`, ports declare traits/types only, `platform.rs` only re-exports                                                                                                                            |
| `graph` cycles                                                                               | Cargo refuses crate cycles; module cycles inside a crate are legal Rust and are not checked                                                                                                                                                                                                    |
| `graph` orphans                                                                              | `[[mod_tree]] declared-modules`: a file no `mod` declares is never compiled; `test-modules-are-cfg-test`                                                                                                                                                                                       |
| `graph` reach (domain/use cases reach no adapter, contracts reach nothing)                   | the crate kinds: domain and application cannot depend on infrastructure/interface crates, so nothing they reach can either; contracts names serde-level externals only                                                                                                                         |
| repo-wide `deny` (`@effect/sql-pg` only in database)                                         | `deny.toml`: tokio-postgres/deadpool-postgres wrapped by `database`; openssl/native-tls banned; plus the crate kinds                                                                                                                                                                           |
| `exports` (bus factories at composition roots, no whole-library imports)                     | `[[uses]] bus-factories-at-composition-roots`, `no-whole-library-imports`, `lives-only-at-composition-roots`                                                                                                                                                                                   |
| `local/no-cross-schema-sql-access` (`SCHEMA_BY_MODULE`)                                      | `[[sql]] no-cross-schema-sql`, same table (`role → platform`), same quoted/CTE/`unnest` handling, plus function calls, `DO UPDATE SET` and `excluded.`                                                                                                                                         |
| `#![forbid(unsafe_code)]`, workspace lints (ADR-0041)                                        | `[[crate_check]]` (5): declared kind, workspace member, no renamed workspace deps, `[lints] workspace = true`, `#![forbid(unsafe_code)]` on every target root                                                                                                                                  |
| probes, `lint:rules`, `lint:edges`, vacancy                                                  | load-time self-check + `cargo xtask arch-probes` (fixture copies, real `cargo metadata`, real `deny.toml`)                                                                                                                                                                                     |

### Phase 3: every message is grouped, every event pinned

Two TS checks had no Rust counterpart. `cqrs-runtime.test.ts` ("every declared message belongs
to a group") becomes `[[grouped]] messages-belong-to-a-group`: syn reads every non-test file of an
application tier for `impl … Message for X` (inline modules included, `#[cfg(test)]` ones not) and
refuses an `X` that the tier's `mod.rs` does not name inside a `*_group!` macro. A syntactic rule
over the whole tier is stronger than a registry a module would have to fill in by hand, which can
itself be forgotten. The events half of `cqrs-serializable.test.ts` becomes `[[requires]]
events-test`: an `events.rs` owes `events_test.rs`, since an event's JSON is what the durable
outbox stores. Both carry probes; the fixture gained a grouped command and an events test.

### Phase 2b: repositories need the platform's persistence helpers

The role and user modules showed that a repository Live is written on two helpers the TS server
keeps in `globals/infrastructure/database/`: the specification compiler and the database-error
translation, and that a query needs the translation too. `module-infrastructure` now admits
`platform-infra`, and the translation moved into `database` (which gained `cqrs-core` and
`unit-of-work-core`, both serde + thiserror only) so `module-application` did not have to.
`lives-only-at-composition-roots` gained `platform_infra::**::*Live`, since `platform-infra`
re-exports its Lives by type name (`database::TransactionDriverLive`) as well as from `*_live`
modules; `arch-probes` pins both the refusal and the allowed `criteria_to_where`.

`cqrs` takes `unit-of-work-core` as an optional dependency its `testing` feature turns on, so
`testing::Sample` covers `PersistenceUnavailable` (the orphan rule lets no module crate implement
it); `arch-probes` pins that the `unit-of-work` runtime stays refused. `exports-declare-grants-only`
now reads `^{module}(_[a-z]+)*_access_(…)$`: a consumer qualifier (`user_sign_in_access_queries`)
names a second subset, as `userSignInAccessQueries` does in TypeScript, while the module prefix
stays bound.

### The audit: every goodbones node and rule, and its Rust counterpart (Phase 4c)

Every node of `packages/server/architecture.yaml`, the server-relevant parts of the root manifest
(`deny`, `exports`, `graph`, `limits`), the `scripts/lint-rules/*` that reach the server and the edge
table of `scripts/architecture-edges.mjs`, walked against the finished tree (all seven modules,
platform-worker, jobs). **M** = mapped to an existing Rust check, **N** = a rule this audit added,
**D** = dropped on purpose, with the reason. Rule ids are `crates/architecture.toml`'s unless marked
`deny.toml`, _cargo_ (the crate graph / compiler) or _clippy_.

| #   | goodbones node / rule                                                              | Rust counterpart                                                                                             |     |
| --- | ---------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ | --- |
| 1   | server `surface: no-default-exports`                                               | — Rust has no default export                                                                                 | D   |
| 2   | server `surface: no export *`                                                      | `no-whole-library-imports` for the libraries; a `pub use x::*` re-export elsewhere is not policed            | D   |
| 3   | server `name: kebab-case`                                                          | `snake-case`                                                                                                 | M   |
| 4   | `platform/worker/main.ts` imports / importedBy                                     | crate kind `platform-worker`; no kind lists it, so nothing depends on it (real-tree edge: app → it refused)  | M   |
| 5   | `platform/worker/main.ts` surface (workerd reads every export)                     | — workers-rs registers handlers by `#[event]`, not by export                                                 | D   |
| 6   | `globals/application/ddd/` imports (cqrs, unit-of-work only)                       | `kernel-ddd-is-domain-safe`                                                                                  | N   |
| 7   | `ddd/specification.ts` (effect only)                                               | `kernel-ddd-is-domain-safe`                                                                                  | N   |
| 8   | `ddd/ids/` imports nothing                                                         | `kernel-ids-are-leaves`                                                                                      | N   |
| 9   | `globals/application/ports/` (cqrs)                                                | kernel kind `optional`: cqrs, authz, async-trait only behind the `application` feature                       | N   |
| 10  | `globals/infrastructure/` imports                                                  | crate kind `platform-infra`                                                                                  | M   |
| 11  | `infrastructure/auth/` (no database)                                               | `platform-seams-name-no-persistence`                                                                         | N   |
| 12  | `infrastructure/config/` (effect only)                                             | `platform-config-is-a-leaf`                                                                                  | N   |
| 13  | `infrastructure/cqrs/` (no `@org/database`)                                        | — `cqrs_runtime` builds the durable unit of work over the database client, which TS did in `main.ts`         | D   |
| 14  | `infrastructure/database/criteria-to-sql.ts` (no `@org/database`)                  | — Rust `criteria_to_where` emits the database crate's `SqlParam`                                             | D   |
| 15  | `infrastructure/events/`                                                           | crate kind `platform-infra`                                                                                  | M   |
| 16  | `infrastructure/observability/` (config only)                                      | `platform-seams-name-no-persistence`                                                                         | N   |
| 17  | `infrastructure/runtime/` (host seams, no database)                                | `platform-seams-name-no-persistence`                                                                         | N   |
| 18  | `infrastructure/email/ports/`                                                      | `kernel::ports::mailer`, under the kernel kind                                                               | M   |
| 19  | `infrastructure/email/adapters/` (no database)                                     | `platform-seams-name-no-persistence` (mailer_live composes the cap, so it is exempted with it)               | N   |
| 20  | `infrastructure/email/quota/` (database; never a concrete transport)               | `platform-seams-name-no-persistence` exemption + `mail-cap-wraps-any-transport`                              | N   |
| 21  | `framework/http/api.ts`, `http-endpoint.ts` (no module)                            | _cargo_: platform-infra's kind names no module                                                               | M   |
| 22  | `framework/middlewares/` (no database)                                             | `platform-seams-name-no-persistence` (`auth/`, `http/`)                                                      | N   |
| 23  | `framework/modules/`                                                               | — no Rust counterpart folder; app composes modules                                                           | D   |
| 24  | `modules/{module}/` deny a Live                                                    | `lives-only-at-composition-roots`                                                                            | M   |
| 25  | `modules/{module}/` deny another module except exports/platform/module             | _cargo_: module kinds name no peer crate except `-exports` (imports) and `-module` (module)                  | M   |
| 26  | `modules/{module}/` deny another module's `platform.ts`                            | `platform-surface-only-at-roots`                                                                             | N   |
| 27  | `modules/{module}/` importedBy modules and tests                                   | _cargo_: only module, app and test-support kinds list `*-module`                                             | M   |
| 28  | `*.platform.ts` imports: no adapter but a client live/fake                         | `platform-reexports-no-adapters`                                                                             | N   |
| 29  | `*.platform.ts` importedBy the roots                                               | _cargo_ + `platform-surface-only-at-roots`                                                                   | M   |
| 30  | `*.platform.ts` surface: re-exports only                                           | `platform-reexports-only`                                                                                    | M   |
| 31  | `*.imports.ts` imports exports only                                                | crate kind `module-imports` (`*-exports`)                                                                    | M   |
| 32  | `*.imports.ts` importedBy acl / events                                             | `infrastructure-imports-only-in-acl`, `interface-imports-only-in-events`                                     | M   |
| 33  | `*.module.ts` imports / importedBy                                                 | crate kind `module-module` (`*-module`)                                                                      | M   |
| 34  | `*.exports.ts` importedBy imports                                                  | crate kinds + `deny.toml` `<m>-exports` wrappers                                                             | M   |
| 35  | `*.exports.ts` surface: `<module>Access*` names, no re-export                      | `exports-declare-grants-only`                                                                                | M   |
| 36  | `commands/` imports                                                                | `commands-no-database` + _cargo_                                                                             | M   |
| 37  | `commands/*.handler.ts` requires test                                              | `command-handler-test`                                                                                       | M   |
| 38  | handler surface `one-handler-export`                                               | `one-handler-per-file`                                                                                       | M   |
| 39  | handler surface `camel-case-value-exports`                                         | _rustc_ `non_snake_case` / `non_upper_case_globals`                                                          | M   |
| 40  | `queries/` imports (ids, acl ports, database)                                      | `queries-read-models-only`                                                                                   | M   |
| 41  | `queries/*.handler.ts` requires integration test                                   | `query-handler-integration-test`                                                                             | M   |
| 42  | `event-handlers/` imports                                                          | `event-handlers-like-commands`                                                                               | M   |
| 43  | `event-handlers/*.handler.ts` requires test                                        | `event-handler-test`                                                                                         | M   |
| 44  | `sagas/` imports (events, ids, commands' messages)                                 | `sagas-bus-only`                                                                                             | M   |
| 45  | `sagas/*.saga.ts` requires test                                                    | `saga-test`                                                                                                  | M   |
| 46  | `policies/` imports (read models only)                                             | `policies-read-models-only`                                                                                  | M   |
| 47  | `infrastructure/` deny interface                                                   | _cargo_: the infrastructure kind does not list `{module}-interface`                                          | M   |
| 48  | `infrastructure/repositories/` deny commands, queries, bus                         | `repositories-dumb-persistence` (now also no client, no ACL adapter)                                         | M   |
| 49  | `repositories/` allow criteria-to-sql, translate-database-errors only              | `infrastructure-platform-infra-helpers`                                                                      | N   |
| 50  | `infrastructure/clients/` imports (declared SDKs, config, issuer transport)        | infrastructure kind `only` + `sdks-only-in-clients` + `infrastructure-platform-infra-helpers`                | N   |
| 51  | client adapter → `@org/database` refused (edge)                                    | `clients-no-persistence`                                                                                     | N   |
| 52  | `infrastructure/acl/` imports (imports gateway, acl ports, cqrs)                   | `acl-adapters-translate-only` + `infrastructure-imports-only-in-acl`                                         | N   |
| 53  | `interface/http/`, `interface/cli/` imports                                        | `endpoints-reach-use-cases` (now also no persistence, events, mail or bus runtime)                           | M   |
| 54  | `ports/clients` importedBy port-consumers (httpDeps)                               | `endpoint-groups-wire-client-ports`; endpoints themselves may no longer name a client port                   | N   |
| 55  | `*.endpoint-groups.ts` named like `{module}`                                       | — the file is always `endpoint_groups.rs`                                                                    | D   |
| 56  | `*.endpoint.ts` requires integration test; login/logout `requiresNot`              | `endpoint-integration-test`, `login-logout-endpoint-unit-token`                                              | M   |
| 57  | `*.util.ts` imports: a leaf                                                        | `interface-utils-are-leaves` (contracts and platform-infra's HTTP vocabulary allowed: Rust utils map errors) | N   |
| 58  | `*.util.ts` requires test                                                          | `util-test`                                                                                                  | M   |
| 59  | `interface/events/` imports                                                        | `event-adapters-translate`, `interface-imports-only-in-events`                                               | M   |
| 60  | `*.event-adapter.ts` requires test                                                 | `event-adapter-test`                                                                                         | M   |
| 61  | `domain/` imports (effect, ddd)                                                    | crate kind `module-domain` + `domain-kernel-without-application` + `domain-no-ambient-io`                    | M   |
| 62  | `domain/domain-services/` imports (any subdomain)                                  | `subdomain-isolation` (`from_not` domain_services)                                                           | M   |
| 63  | `*.domain-service.ts` requires test                                                | `domain-service-test`                                                                                        | M   |
| 64  | `ports/clients/*.client.ts`, `ports/acl/*.acl.ts` require adapter trios            | `client-port-adapters`, `acl-port-adapters`                                                                  | M   |
| 65  | `ports/acl` importedBy acl-port-consumers (not endpoints)                          | `endpoints-reach-use-cases`                                                                                  | M   |
| 66  | port surface `port-declares-no-value`                                              | `ports-declare-types-only`                                                                                   | M   |
| 67  | `domain/{subdomain}/` imports own subdomain                                        | `subdomain-isolation`                                                                                        | M   |
| 68  | `*.root.ts` named like `{subdomain}`                                               | `root-named-for-subdomain`                                                                                   | M   |
| 69  | `*.root-ops.ts` importedBy domain, command handlers, the repository fake           | `root-ops-only-from-command-handlers`                                                                        | M   |
| 70  | `*.root-ops.ts` requires test                                                      | `root-ops-test`                                                                                              | M   |
| 71  | `constituent-ops` importedBy domain only                                           | `constituent-ops-are-domain-private`                                                                         | N   |
| 72  | `constituent-ops`, `specification` require tests                                   | `constituent-ops-test`, `specification-test`                                                                 | M   |
| 73  | `*.repository.ts` importedBy (no endpoint, policy, event adapter)                  | the tier rules 40, 46, 53, 59                                                                                | M   |
| 74  | `*.repository.ts` requires live + fake + integration test                          | `repository-port-adapters`                                                                                   | M   |
| 75  | `*.repository.ts` members (find\* vs write vocabulary)                             | `repository-vocabulary`                                                                                      | M   |
| 76  | `test-utils/` imports                                                              | crate kind `test-support`                                                                                    | M   |
| 77  | the four test-file kinds (`server-*-test-file`)                                    | — a Rust test sees its crate's deps; the kinds' `dev_*` lists are the equivalent                             | D   |
| 78  | `test-exports-nothing`                                                             | — a private `#[cfg(test)] mod` cannot be named; `test-modules-are-cfg-test`                                  | D   |
| 79  | root `deny`: nothing imports a spec file                                           | `test-modules-are-cfg-test`                                                                                  | M   |
| 80  | root `deny`: the SQL driver only in `@org/database`                                | `deny.toml` tokio-postgres / deadpool-postgres wrappers                                                      | M   |
| 81  | root `deny`: the RPC transport behind cqrs                                         | — no RPC transport in the Rust server                                                                        | D   |
| 82  | root `deny`: Alchemy only in `@org/infra`                                          | — Alchemy is not a Rust dependency                                                                           | D   |
| 83  | root `deny`: Better Auth only in `@org/identity`                                   | — the identity Worker stays TypeScript; no kind grants an IdP library                                        | D   |
| 84  | root `deny`: visual libraries only in component primitives                         | — frontend                                                                                                   | D   |
| 85  | root `deny`: `cloudflare:workers` only in `platform/worker/`                       | `deny.toml` `worker` wrapped by `platform-worker`                                                            | N   |
| 86  | `exports: bus-factories-at-composition-roots`                                      | `bus-factories-at-composition-roots`                                                                         | M   |
| 87  | `exports: no-whole-server-utils-imports`                                           | `no-whole-library-imports`                                                                                   | M   |
| 88  | `exports: no-effect-namespace-imports`                                             | — Effect-only                                                                                                | D   |
| 89  | `graph: no-cycles`                                                                 | _cargo_ refuses crate cycles; module cycles inside a crate are legal Rust                                    | M   |
| 90  | `graph: no-orphans`                                                                | `declared-modules`                                                                                           | M   |
| 91  | `reach: domain-reaches-no-adapter`, `use-cases-reach-no-adapter`                   | _cargo_: domain and application kinds list no adapter crate                                                  | M   |
| 92  | `reach: globals-reach-modules-only-through-barrels`                                | _cargo_: platform-infra lists no module; app reaches `*-module` only                                         | M   |
| 93  | `reach: contracts-reach-nothing`                                                   | crate kind `contracts`                                                                                       | M   |
| 94  | `reach: web-never-reaches-the-server`                                              | — frontend                                                                                                   | D   |
| 95  | `limits.unrestricted` / `partial`                                                  | — every crate kind is an allowlist; there is no unrestricted tier to cap                                     | D   |
| 96  | `limits.coverage` (rule reach per family)                                          | — replaced by the fixture's vacancy check (`arch-probes`)                                                    | D   |
| 97  | `conformance.vacant`                                                               | `arch-probes`: every rule must select something in the fixture                                               | M   |
| 98  | `conformance.slack`                                                                | `allowlist-slack`, `[slack] ceiling = 0`                                                                     | N   |
| 99  | `conformance.concentration`                                                        | crate kind `only`: a per-module grant is written per module                                                  | N   |
| 100 | `conformance.residue`, campaigns, the baseline                                     | — no carried debt; every module file is under a closed `[[folder]]`                                          | D   |
| 101 | `local/no-cross-schema-sql-access`                                                 | `no-cross-schema-sql`                                                                                        | M   |
| 102 | `local/no-array-push-spread`                                                       | — no Rust analogue                                                                                           | D   |
| 103 | `local/no-deep-relative-imports`, `no-relative-import-outside-package`             | — `crate::` paths; _cargo_ for the package boundary                                                          | D   |
| 104 | edge table, refused rows naming the server (≈ 100)                                 | the rule each row's target falls under, above; 38 of them re-run over the real tree (below)                  | M   |
| 105 | edge rows for node:crypto, effect/rpc, Alchemy, Better Auth, web, jobs → contracts | — no Rust meaning, or covered by a crate kind (jobs, contracts)                                              | D   |

**Totals: 105 rows — 61 mapped, 23 new, 21 dropped.** The new rules beyond the TS policy, each with a probe:
`no-unsafe-code` and `workspace-forbids-unsafe` (below), `application-no-ambient-io` (the ADR-0040 Clock / Crypto
ports for use cases), `domain-digests-only-in-domain-services`, `base64-only-where-secrets-are-minted`,
`interface-encodes-in-utils`, `endpoint-groups-wire-client-ports`, and the crate-kind fields `only` (an external
granted to named modules) and `optional` (a dependency only a named feature turns on).

### Narrowed allowlists

The module workers' additions, each cut to its use:

- `sha2`: module-domain → auth only, and only in `domain_services/`; module-infrastructure → auth and billing, only in
  `clients/`.
- `base64`: module-application → auth only, only in `commands/`; module-interface → auth only, only in `*_util.rs`;
  module-infrastructure → auth only, only in `clients/`.
- `http`, `url`, `hmac`, `subtle`: module-infrastructure → the module whose client speaks them (http: auth, billing;
  url: auth; hmac, subtle: billing), only in `clients/`.
- `platform-infra` in infrastructure: only `criteria_to_where`, `ColumnMap`, `WhereFragment` and the `HttpClient`
  port (`infrastructure-platform-infra-helpers`).
- client ports in endpoints: only from `endpoint_groups.rs`; the unused `{module}_infrastructure::clients::*::client`
  grant is gone.
- `unit-of-work-core` in cqrs: must stay optional, enabled only by `testing` (`optional`).
- `kernel`'s cqrs, authz, async-trait: optional, enabled only by `application`.
- Slack removed 65 entries no crate took — among them module-domain's `cqrs-core` / `unit-of-work-core` (a domain
  gets the vocabulary through the kernel), module-infrastructure's `{module}-application`, `unit-of-work`,
  `openidconnect`, `rand`, `futures`, module-interface's `cookie`, `tower`, `tracing`, platform-infra's
  `openidconnect`, `rustls`, `tower-http`, and lib-authz's `cqrs`. A kind whose every crate takes nothing yet (jobs'
  stub) counts as vacant, not slack — goodbones' rule for a tier declared ahead of its first file.

### Real-tree edges (`lint:edges` over the finished tree)

`arch-probes` now also copies the real workspace (root manifests, `crates/`, `xtask/src`) and requires it to pass
every rule, slack included, then runs 38 edges against it with expected verdicts — todos-domain → database refused,
todos-application → organization-exports refused (xtask and cargo-deny), todos-imports → organization-exports
allowed, organization's ACL adapter → its imports gateway allowed and → database refused, wallet's event adapter →
its imports gateway allowed, a todos endpoint → the gateway refused, a query → the repository or the root refused and
→ a branded id allowed, app → platform-worker and → workers-rs refused, `unsafe {}` in platform-worker, xtask and a
test refused, and database dropping `bytes` refused as slack. Edges that only add a source line run in memory over
the loaded tree; dependency edges run on a disk copy through `cargo metadata` and cargo-deny.
`cargo xtask arch-facts [prefix]` prints the paths the parser reads per file — goodbones' `architecture facts` —
which every new `[[uses]]` rule above was written against.

### Unsafe

`unsafe_code = "forbid"` is set once in `[workspace.lints.rust]` and reaches every member through `[lints] workspace
= true` (`lints-workspace`), platform-worker and xtask included; every target root repeats `#![forbid(unsafe_code)]`
(`forbid-unsafe-code`). Two checks were added: `workspace-forbids-unsafe` refuses a root manifest that relaxes the
level, and `no-unsafe-code` reads every file's tokens — tests and macro bodies included, comments and strings not —
so `unsafe` fails `arch` even in a crate that dropped both lints. That matters for platform-worker most: its `lib.rs` is `#![cfg(target_arch = "wasm32")]`, so a host
`cargo clippy` compiles none of it, and only the wasm build or the token scan would see an `unsafe` block there. cargo-geiger was not added: its job (counting
`unsafe` in our own code) is what `no-unsafe-code` does, and its dependency-tree report reads every registry crate on
every run.

### Coverage: one merged number, a ratchet

`pnpm coverage:rust` (`cargo xtask coverage`) runs the unit suite and the integration suite (`DATABASE_URL_TEST`,
`--test-threads=1`) under one cargo-llvm-cov instrumentation and reports once, failing under the floors in
`coverage-rust.toml` — the TS rule's shape: neither suite is gated alone, the floors are the measured value rounded
down, and they rise, never fall. platform-worker and xtask are not instrumented (no test reaches a workerd entrypoint
or the task runner); test files, `tests/` and `src/bin/` entrypoints are outside the report. Measured at Phase 4c:
**lines 90.86%, regions 87.37%, functions 87.69%** → floors 90 / 87 / 87. Install with
`cargo install --locked cargo-llvm-cov` and `rustup component add llvm-tools-preview`. It is a named gate beside
`check:rust`, as `pnpm coverage` is beside `check:all`, because it needs the database.

### Consciously dropped

- **Per-test-kind allowlists** (`server-unit-test-file` …): a Rust test is a module of the crate it tests and sees
  that crate's dependencies; the crate kinds' `dev_*` lists are the equivalent, and test files are exempt from
  `[[uses]]` (a query's integration test seeds through the repository, as in TS).
- **`test-exports-nothing` / "nothing imports a test"**: a private `#[cfg(test)] mod x_test;` cannot be named from
  outside its parent, which `test-modules-are-cfg-test` guarantees.
- **No default exports, `export *`, camelCase value exports, `no-effect-namespace-imports`,
  `no-array-push-spread`, the relative-import rules**: TypeScript-only shapes; rustc's naming lints cover case.
- **`endpoint-groups` named like the module**: the file is always `endpoint_groups.rs`.
- **Fine tiers inside `kernel` and `platform-infra`** (globals' `ddd/`, `ports/`, `auth/`, `config/` …): those crates
  do not exist yet; their crate kinds hold the coarse boundary, and Phase 2 adds `[[folder]]`/`[[uses]]` rules for
  their layout when it is written.
- **Baseline, campaigns, rule-coverage floors, the residue/vacant/concentration ceilings**: there is no carried debt
  to ledger; vacancy is measured against the fixture by `arch-probes`, slack by `allowlist-slack` (ceiling 0), and
  concentration answered by per-module `only` grants.
- **cargo-pup and `clippy.toml` per-tier `disallowed-methods`**: replaced by the xtask rules above.

## Consequences

- A new module needs no edit to any policy file: its crates fall under the `{module}` kinds and folder rules as they
  appear. A new module name needs one line per ban in `deny.toml` (the xtask already covers it).
- `bus-factories-at-composition-roots` names the libraries' real factories (`make_command_bus`, `make_query_bus`,
  `merge_dispatch_tables`, `EventBusBuilder`, `make_unhandled_failures`, `make_unit_of_work`,
  `make_durable_unit_of_work`); the platform-infra `*_live` names are still a guess Phase 2 reconciles.
- `arch-probes` needs cargo-deny installed (`cargo install --locked cargo-deny`) and takes about two and a half minutes
  in a debug build: every dependency edge is a disk copy through `cargo metadata`.
- `platform-surface-only-at-roots` admits `*_module::platform::*Module` from another module's `module` crate: the
  real `module.rs` files name `RoleModule` through `platform`, where TS names `role.module.ts`. Moving the record to
  the module crate's root is a follow-up for the module owners; the allowance then tightens to roots only.
- Allowlists are deliberately tight for module crates and generous for platform crates; widening one is an edit to
  `crates/architecture.toml`, in review.

## Related

ADR-0008, ADR-0020, ADR-0022, ADR-0024, ADR-0025, ADR-0027, ADR-0028, ADR-0032, ADR-0041.
