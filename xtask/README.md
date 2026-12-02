# `xtask`

The repository's Rust task runner, invoked as `cargo xtask <command>` (ADR-0042).

- `cargo xtask arch` checks the workspace against `crates/architecture.toml`: crate-edge allowlists (from
  `cargo metadata`), folder layout, sibling parity, naming, file surfaces, intra-crate `use`/path rules, banned
  calls, cross-schema SQL, `#![forbid(unsafe_code)]` and workspace lints. `--root DIR` checks another workspace.
  It refuses to run if any rule does not reject its own probe.
- `cargo xtask arch-probes` plants every rule's probe, plus the table in `src/probes.rs`, in copies of
  `fixtures/workspace` and asserts each is refused or allowed — by the xtask and by cargo-deny with the repository's
  `deny.toml` (install it with `cargo install --locked cargo-deny`).
- `cargo xtask arch-facts [PREFIX]` prints every path the parser reads per file — what a `[[uses]]` rule matches.
- `cargo xtask coverage` (`pnpm coverage:rust`) runs the unit and integration suites under one cargo-llvm-cov
  instrumentation and holds the merged report to the floors in `/coverage-rust.toml`; it needs `DATABASE_URL_TEST`
  (`cargo install --locked cargo-llvm-cov`, `rustup component add llvm-tools-preview`).

`fixtures/workspace` is outside the workspace and never built; its `vendor/` stubs stand in for registry crates.
