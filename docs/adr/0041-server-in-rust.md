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
`docs/rust-rewrite/PLAN.md`, which stays the working document until cutover folds it into ADRs and `.claude/rules/`.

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
  joins `pnpm check:all` at cutover.

## Consequences

- Two toolchains build the repository until cutover, and the server's behaviour is specified twice: by the TS source
  and its tests, which remain the spec, and by the Rust crates that reproduce it.
- `cargo::unused_workspace_dependencies` is allowed while pins land ahead of the crates that use them.
- The goodbones manifest keeps governing the TS packages; the server's entries leave it at cutover.

## Related

ADR-0002, ADR-0008, ADR-0024, ADR-0027, ADR-0032.
