# `xtask`

The repository's Rust task runner, invoked as `cargo xtask <command>`. `arch` will check what the crate graph cannot express (layout, sibling parity, naming, `#![forbid(unsafe_code)]`, cross-schema SQL) against `crates/architecture.toml`, and `arch-probes` will prove each rule still rejects a planted violation.
