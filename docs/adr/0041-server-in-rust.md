# ADR-0041: The server in Rust

- Status: Accepted
- Date: 2026-12-02

## Context and Problem Statement

`@org/server`, `@org/jobs` and the server half of `@org/database` are an Effect v4 application. The patterns this
codebase teaches — hexagonal modules, a typed command/query bus, a unit of work with after-commit events, policies
over read models, architecture enforced as configuration — are not specific to Effect, and the question is whether
they survive translation into a language whose compiler enforces the crate graph by construction.

## Decision

The server portion is rewritten in Rust, in one Cargo workspace at the repository root, while every other package
stays TypeScript. The HTTP wire is the contract: paths, status codes, JSON bodies, cookies and bearer tokens stay
byte-compatible with `packages/contracts`, so web, cli, mcp and the acceptance suite run unchanged against it. The TS
server stays in place as the reference implementation until the cutover phase deletes it.

The working decisions — crate layout, dependency rules between crates, how each Effect idiom and ADR-0024 stereotype
translates, the third-party crates, how each goodbones rule family is enforced, the gates and the phases — live in
`docs/rust-rewrite/PLAN.md`, the working document until cutover; it is kept as the historical plan, and what
outlived it is in this ADR, ADR-0042, ADR-0043, the crates' READMEs and `.claude/rules/`.

Phase 0 established the skeleton:

- A virtual workspace whose `members` list each top-level crate under `crates/` by name and glob the two families
  (`crates/libs/*`, `crates/modules/*/*`), plus `xtask`, with no `exclude`: a bare `crates/*` glob would match the
  `libs/` and `modules/` folders themselves, and excluding them drops their globs' members too. A new library or
  module crate never edits the root manifest; a new top-level crate does, and `cargo xtask arch` refuses a Cargo.toml
  under `crates/` that is not a member (ADR-0042). Cargo refuses a member glob that matches nothing, so
  `crates/modules/.keep/README.md` holds the module glob open until the first module exists.
- The toolchain is pinned in `rust-toolchain.toml`; every third-party crate is pinned exactly in
  `[workspace.dependencies]`, with rustls wherever TLS is involved and no openssl in the graph.
- `unsafe_code` is forbidden workspace-wide and every crate root also carries `#![forbid(unsafe_code)]`. Clippy denies
  `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, `dbg!` and printing to stdout; `clippy.toml` admits them in
  tests.
- `pnpm check:rust` runs `cargo fmt --check`, clippy with `-D warnings`, the unit suite and `cargo xtask arch`. It
  joined `pnpm check:all` at cutover.

## Cutover (Phase 4b, 2026-12-02)

The Rust Worker served the stack (`pnpm dev`, `test:workers`, `test:acceptance`) before anything was deleted. Then:

- **Deleted:** `packages/server` (620 files), `packages/jobs` (11) and `packages/database` (56) — the whole package,
  not only its server half: its one remaining consumer, `@org/acceptance`, reset the test database through
  `resetAndMigrate`, and now runs the Rust migrator (`cargo run -p database --bin migrate -- reset --test`) through
  Effect's `ChildProcessSpawner`. Cargo rebuilds the binary only when it changed. Also deleted:
  `crates/database/scripts/schema-parity.sh` (it diffed the two migrators), `scripts/lint-rules/no-cross-schema-sql-access.mjs`
  and its helper (the Rust counterpart is `no-cross-schema-sql`).
- **The app's migrations** run from `scripts/migrate-app.mjs`, which reads `.env` beneath the shell's environment and runs
  the Rust binary: `pnpm db:migrate:app`, `db:migrate:test`, `db:reset`. The binary now refuses any argument it does
  not know, so `--test=false` fails instead of migrating `DATABASE_URL`. Better Auth's identity migration stays
  TypeScript in `@org/identity`.
- **The goodbones manifest** lost the server's tree node, the `@` alias, the server's `exports` restrictions
  (bus factories, `@effect-server-utils` namespaces), four of five `reach` rules and the server entries; the sql-pg
  deny now admits no TS package. `lint:rules` keeps every rule id probed — the server's generic probes moved to
  `packages/cli` — and `lint:edges` kept the 37 rows naming no server file; their Rust counterparts are
  `cargo xtask arch-probes`. Floors and ceilings were re-measured over the 375 files left (ADR-0030's ratchet,
  recorded in `architecture.yaml`); Vitest's server, database and jobs floors went with their packages.
- **Gates:** `pnpm check:all` ends with `pnpm check:rust`. CI gained a `rust` job (fmt, clippy, unit, xtask arch,
  cargo-deny, arch-probes, and clippy over `platform-worker` on wasm32) and an integration job running
  `pnpm coverage:rust` against the CI Postgres; e2e and the deploy action migrate with the Rust binary.

## Consequences

- Two toolchains build the repository. Until cutover the server's behaviour was specified twice, by the TS source
  and its tests and by the Rust crates; since cutover the Rust tests and `crates/contracts`' golden fixtures are
  the spec.
- `cargo::unused_workspace_dependencies` is allowed while pins land ahead of the crates that use them.
- The goodbones manifest governs the TS packages only; the server's entries left it at cutover.

## Related

ADR-0002, ADR-0008, ADR-0024, ADR-0027, ADR-0032.
