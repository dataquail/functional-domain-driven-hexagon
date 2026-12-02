# Project conventions

Hexagonal architecture, DDD. The server is a Rust workspace (`crates/`, ADR-0041) running as a Cloudflare Worker (ADR-0043); every client, the identity Worker and the infrastructure are an Effect v4 TypeScript monorepo (`packages/`). Full rationale lives in `docs/adr/`; the working-memory digests live in `.claude/rules/`.

**Before working in an area, read its rule file** — `.claude/rules/` is not auto-loaded, so pull in the relevant one:

| Working on…                                             | Read                                             | Backing ADRs                             |
| ------------------------------------------------------- | ------------------------------------------------ | ---------------------------------------- |
| Adding/moving crates or files in the server (`crates/`) | `.claude/rules/server-module-layout.md`          | 0002, 0003, 0013, 0022–0024, 0041        |
| New file kind, test, fake, stereotype (parity/layout)   | `.claude/rules/server-file-taxonomy.md`          | 0008, 0042                               |
| Writing or running server (Rust) tests                  | `.claude/rules/server-testing.md`                | 0009, 0042                               |
| Handlers, buses, unit of work, SQL, auth, the Worker    | `.claude/rules/server-effect-and-persistence.md` | 0004, 0006, 0007, 0012, 0020, 0034, 0043 |
| Frontend (`packages/web`, `packages/components`)        | `.claude/rules/frontend.md`                      | 0015, 0019, 0026, 0036, 0037             |
| Any Effect v4 API you are not certain of (TS packages)  | `.claude/rules/effect-v4-source.md`              | —                                        |
| Writing comments (any package or crate)                 | `.claude/rules/comments.md`                      | —                                        |
| Any architectural boundary, file naming, rule probes    | `.claude/rules/architecture-rules.md`            | 0008, 0025, 0027, 0028, 0042             |

## Monorepo map

**The server (Rust, `crates/`, one Cargo workspace at the root):**

| Crate                                        | What it is                                                                                                    |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| `platform-worker`                            | the production server: a Cloudflare Worker built with workers-rs (`fetch`, `queue`, `scheduled`), wasm32 only |
| `app`                                        | the composition root: every module once, the buses, the policy registry, the router                           |
| `modules/<module>/<tier>`                    | the bounded contexts (auth, billing, organization, role, todos, user, wallet), one crate per tier             |
| `libs/{cqrs,unit-of-work,authz}` (+ `-core`) | the typed bus, the unit of work with durable after-commit events, the policy DSL                              |
| `kernel`                                     | shared ids, the specification kit, the event vocabulary, cross-cutting ports                                  |
| `platform-infra`                             | config, transaction driver, outbox/delivery/queue, auth, mailers, HTTP helpers, tracing                       |
| `database`                                   | the Postgres client, row decoding, `migrations/*.sql` and the migrator bin; the only crate naming the driver  |
| `contracts`                                  | the Rust mirror of `packages/contracts`' wire types, pinned by golden fixtures                                |
| `jobs`                                       | cron jobs (session purge), run by the Worker's `scheduled` handler                                            |
| `test-support`                               | the test composition root: integration database, `ServerSuite`, in-memory HTTP client, fakes                  |
| `xtask`                                      | `cargo xtask arch`, `arch-probes`, `arch-facts`, `coverage`                                                   |

**Everything else (TypeScript, `packages/`):**

| Package             | What it is                                                                                  |
| ------------------- | ------------------------------------------------------------------------------------------- |
| `@org/web`          | The SvelteKit app, a Worker in the stack; `/api/*` proxy; Effect Atom + MVVM (0026, 0037).  |
| `@org/components`   | Bespoke Svelte 5 component library (primitives + patterns) + Storybook (ADR-0015, 0036).    |
| `@org/contracts`    | Shared HTTP API contracts, schemas, errors — the wire the Rust server serves byte for byte. |
| `@org/infra`        | The Alchemy stack (Neon, Hyperdrive, Queues); the only package that names Alchemy.          |
| `@org/identity`     | The identity Worker: Better Auth as the OIDC issuer; the only package naming it.            |
| `@org/cli`          | Command-line client (device-flow auth, organizations, todos).                               |
| `@org/mcp`          | MCP (stdio) server exposing the CLI surface as tools.                                       |
| `@org/api-client`   | Shared typed client + credential store for the CLI and MCP.                                 |
| `@org/acceptance`   | Playwright acceptance tests (specs / drivers / pages / infrastructure).                     |
| `@org/test-drivers` | Tier-agnostic page-driver contracts + per-tier adapters (Playwright / RTL).                 |

**The patterns are libraries in the workspace.** The CQRS, unit-of-work and authorization patterns
this codebase teaches are `crates/libs/{cqrs,unit-of-work,authz}`, which replaced the
`@effect-server-utils/*` packages the TS server consumed. ADR-0006, ADR-0007 and ADR-0021 still
describe their design; each crate's README is its reference.

## Commands

| Command                                                      | What it runs                                                                                                                                                                                                                                      |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pnpm check:all`                                             | lint + lint:rules + lint:edges + lint:architecture + typecheck + check:effect + tests + smoke:bins + storybook + check:rust (the full gate)                                                                                                       |
| `pnpm check:rust`                                            | `cargo fmt --check`, clippy `-D warnings` (all targets, all features), the Rust unit suite, `lint:rust-architecture` (`cargo xtask arch` + `cargo deny check`) and `lint:rust-probes` (`cargo xtask arch-probes`)                                 |
| `DATABASE_URL_TEST=postgres://… pnpm test:integration:rust`  | the Rust **integration** suite (`*_integration_test.rs`, `--test-threads=1`); hard-fails if no DB                                                                                                                                                 |
| `DATABASE_URL_TEST=postgres://… pnpm coverage:rust`          | `cargo xtask coverage`: Rust unit + integration under one cargo-llvm-cov run, held to `coverage-rust.toml`'s floors                                                                                                                               |
| `cargo xtask arch-facts [prefix]`                            | what the xtask's parser reads per file — write new `[[uses]]` rules against this                                                                                                                                                                  |
| `pnpm build:server`                                          | `worker-build --release` in `crates/platform-worker`: the server Worker's `build/index.js` + `index_bg.wasm`                                                                                                                                      |
| `pnpm lint`                                                  | oxlint (type-aware, a warning fails) — the whole architecture policy (`architecture/*`), the Effect-native tiers (`effecttsgo/*`, `effect/*`, `anti-slop/*`, ADR-0040) and the ordinary rules — then ESLint over `.svelte` markup (`lint:svelte`) |
| `pnpm check:effect`                                          | `@effect/language-service` diagnostics across all TS projects; fails on any finding at any severity                                                                                                                                               |
| `pnpm lint:rules`                                            | asserts each TS architectural rule still fires on a planted violation (ADR-0025)                                                                                                                                                                  |
| `pnpm lint:edges`                                            | asserts the TS architecture policy still refuses — and allows — the edges it should (ADR-0028)                                                                                                                                                    |
| `pnpm lint:architecture`                                     | the same policy evaluated without a linter, plus the graph rules, the coverage floors, the conformance ceilings and the baseline                                                                                                                  |
| `pnpm architecture:conformance`                              | the full conformance report — residue, vacant nodes, slack (per fragment), concentration, each beside its `limits.conformance` ceiling                                                                                                            |
| `pnpm architecture:campaigns`                                | the campaign status table — none open today; `init` / `prune` / `allow` take the id, then the root                                                                                                                                                |
| `pnpm architecture:coverage`                                 | how much of the TS tree each rule family reaches, and the tiers not yet tightened (ADR-0030)                                                                                                                                                      |
| `pnpm architecture:facts <file>`                             | what the parser reads from one TS file — edges, bindings, members, exports; write new rules against this                                                                                                                                          |
| `pnpm architecture:browser`                                  | the Architecture Browser at http://127.0.0.1:4321 — the tree, every import as an arc, the manifest beside it; redraws as files change                                                                                                             |
| `pnpm test`                                                  | vitest **unit** suite (excludes `*.integration.test.ts`), no DB                                                                                                                                                                                   |
| `DATABASE_URL_TEST=postgres://… pnpm test:integration`       | the TS **integration** suite — `@org/identity` (Better Auth against its own database); hard-fails if no DB                                                                                                                                        |
| `DATABASE_URL_TEST=postgres://… pnpm coverage`               | TS unit + integration merged into ONE coverage number; thresholds in `vitest.config.ts` gate CI                                                                                                                                                   |
| `pnpm deploy:cf --stage <s>` / `pnpm destroy:cf --stage <s>` | `alchemy deploy` / `destroy` — creates or removes real Cloudflare + Neon resources; stages deploy from CI (`preview.yml`, `deploy.yml`, ADR-0039)                                                                                                 |
| `pnpm db:migrate`                                            | the app's migrations (the Rust migrator, `crates/database`), then Better Auth's against `IDENTITY_DATABASE_URL` (deployed: direct URLs)                                                                                                           |
| `pnpm db:migrate:test` / `pnpm db:reset`                     | the Rust migrator against `DATABASE_URL_TEST` / drop every module schema and re-migrate `DATABASE_URL`; both read `.env` beneath the shell                                                                                                        |
| `pnpm dev`                                                   | builds the server Worker, then `alchemy dev`: SvelteKit Worker :3000, server Worker :3001, identity Worker :3002, queues, crons                                                                                                                   |
| `pnpm test:acceptance`                                       | Playwright against its own `alchemy dev` stack (stop `pnpm dev` first), or a deployed `pr-<n>` stage with `ACCEPTANCE_BASE_URL`                                                                                                                   |
| `pnpm test:workers`                                          | workerd smoke tests of the server Worker's `fetch` / `queue` / `scheduled`; builds it first, needs the docker Postgres and free dev ports                                                                                                         |
| `pnpm smoke:bins`                                            | bundles `org` and `org-mcp` with esbuild and runs each the way a user does (`--help`, an MCP `initialize`)                                                                                                                                        |
| `pnpm effect:source`                                         | clone/refresh the Effect v4 source at `reference/effect` (gitignored, pinned to our version)                                                                                                                                                      |

## Always in scope

- **Rust toolchain pin.** `rust-toolchain.toml` pins `1.100.1` with clippy, rustfmt and the `wasm32-unknown-unknown` target; put it on PATH with `export PATH=/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH`. Every third-party crate is pinned exactly in `[workspace.dependencies]`; rustls wherever TLS is involved, no openssl. `cargo-deny` 0.22, `worker-build` 0.9.0 and (for coverage) `cargo-llvm-cov` are the tools the gates need.
- **No `unsafe`, no panics.** `unsafe_code = "forbid"` workspace-wide and `#![forbid(unsafe_code)]` on every target root — not in tests, not in xtask. Clippy denies `unwrap`, `expect`, `panic!`, indexing and string slicing outside tests: in the Worker a panic aborts the instance. Errors are typed (`thiserror`, the TS `_tag`), defects are `Failure::Defect`.
- **The wire is the contract.** Paths, status codes, JSON bodies (`{"_tag": …}`), cookies and bearer tokens stay byte-compatible with `packages/contracts`; `crates/contracts`' golden fixtures (`pnpm contracts:golden`) pin it.
- **Effect v4 baseline (TS packages).** Pinned to `effect@4.0.2` (exact — `effect/*` modules marked `@stability unstable` may still break on a bump). Domain result idiom is `effect/Result`; errors are `Schema.TaggedError`; services are `Context.Service<Self, Shape>()("Id")` with an explicit `Layer`. Effect v4 ships no API docs, so **read the v4 source instead of recalling its API** — `pnpm effect:source` puts a pinned, gitignored checkout at `reference/effect`; `.claude/rules/effect-v4-source.md` says what lives where.
- **Node 24.21.0** (`.nvmrc`). Tailwind compiles through `@tailwindcss/vite`; on Node 22 Alchemy's dev server broke its loaders.
- **Comments are a last resort** — code is self-documenting, behavior is documented through tests. Full policy: `.claude/rules/comments.md`.
