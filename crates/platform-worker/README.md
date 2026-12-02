# `platform-worker` (spike)

SPIKE for ADR-0043 (proposed): the server as a Cloudflare Worker via workers-rs, the counterpart of
`packages/server/src/platform/worker/main.ts`. A workspace member whose code and dependencies exist only on wasm32: natively it is an empty crate.
Evidence and measurements: `docs/rust-rewrite/workers-spike-report.md`.

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH
rustup target add wasm32-unknown-unknown
cargo install worker-build --version 0.9.0 --locked
worker-build --release                      # → build/index.js + build/index_bg.wasm
cp ../../docs/rust-rewrite/rust-server.spike.ts.txt ../../packages/infra/src/stack/rust-server.spike.ts
cd ../../packages/infra
alchemy dev src/stack/rust-server.spike.ts --env-file <env>   # Node 24
```

`/__spike/noop` and `/__spike/build` exist only to measure the per-invocation build.
