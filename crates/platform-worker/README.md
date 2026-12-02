# `platform-worker`

The production server: a Cloudflare Worker built with workers-rs (ADR-0043), the counterpart of
`packages/server/src/platform/worker/main.ts`. A workspace member whose code and dependencies
exist only on wasm32, so natively it is an empty crate. The stack's server Worker
(`packages/infra/src/stack/workers.ts`) uploads its build as is.

```bash
cargo install worker-build --version 0.9.0 --locked   # rust-toolchain.toml brings the wasm32 target
pnpm build:server                                      # → build/index.js + build/index_bg.wasm
```

`pnpm dev`, `pnpm deploy:cf`, `pnpm test:workers` and the acceptance suite's stack run
`pnpm build:server` first. A panic aborts the instance: see ADR-0043.
