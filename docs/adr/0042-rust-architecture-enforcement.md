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
  `id`, a didactic `message` (what to do) and a `probe` it must refuse. 111 rules today.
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
  **134 refused, 24 allowed**.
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
- **Baseline, campaigns, coverage floors, conformance ceilings**: there is no carried debt to ledger; vacancy is
  measured against the fixture by `arch-probes`.
- **cargo-pup and `clippy.toml` per-tier `disallowed-methods`**: replaced by the xtask rules above.

## Consequences

- A new module needs no edit to any policy file: its crates fall under the `{module}` kinds and folder rules as they
  appear. A new module name needs one line per ban in `deny.toml` (the xtask already covers it).
- `bus-factories-at-composition-roots` names the libraries' real factories (`make_command_bus`, `make_query_bus`,
  `merge_dispatch_tables`, `EventBusBuilder`, `make_unhandled_failures`, `make_unit_of_work`,
  `make_durable_unit_of_work`); the platform-infra `*_live` names are still a guess Phase 2 reconciles.
- `arch-probes` needs cargo-deny installed (`cargo install --locked cargo-deny`) and takes about fifteen seconds.
- Allowlists are deliberately tight for module crates and generous for platform crates; widening one is an edit to
  `crates/architecture.toml`, in review.

## Related

ADR-0008, ADR-0020, ADR-0022, ADR-0024, ADR-0025, ADR-0027, ADR-0028, ADR-0032, ADR-0041.
