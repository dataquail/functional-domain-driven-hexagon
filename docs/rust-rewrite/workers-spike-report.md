# Spike: the Rust server as a Cloudflare Worker (workers-rs)

> Historical: the spike that led to ADR-0043 (Accepted). Phase 4a made `crates/platform-worker` the
> production server and moved the dev stack below into `packages/infra/src/stack/workers.ts`.

Decision input for [ADR-0043](../adr/0043-rust-server-hosting.md). Date: 2026-12-02. Branch
`zacharyweidenbach/rs-workers-spike`, on top of Phase 3 (modules: role, user, organization, auth).

**Verdict: yes.** The whole `app` composition compiles to `wasm32-unknown-unknown`, runs under
workerd through `alchemy dev` with today's bindings, and serves `fetch`, `queue` and `scheduled`
against the docker Postgres through the local Hyperdrive. It took six small cfg seams in three shared
crates (`database`, `platform-infra`, `unit-of-work`) plus a narrowing of two workspace feature pins.
Nothing in `app`, `kernel`, `cqrs`, `authz`, `contracts` or any module changed. No `unsafe` in our
code: the spike crate keeps `#![forbid(unsafe_code)]` through the `#[event]` macros.

Toolchain: Rust 1.100.1, `wasm32-unknown-unknown`, `worker` 0.9.0, `worker-build` 0.9.0 (installs
`wasm-opt` 133 and esbuild 0.28.2 on first run), workerd 1.20260918.1 via Alchemy 2.0.0-beta.81,
Node 24.21.0.

## 1. Does `crates/app` compile for wasm32?

As the branch stood: **no**. The first error was mio:

```
error: This wasm target is unsupported by mio (only the WASI and Emscripten wasm targets are supported). If using Tokio, disable the net feature.
  --> mio-1.2.5/src/lib.rs:47:1
```

After the changes below, `cargo clippy -p platform-worker --target wasm32-unknown-unknown -- -D warnings`
(workspace lints) and `worker-build --release` are clean, and natively `cargo fmt --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, the unit suite (76 result lines, 0 failed),
the integration suite against `DATABASE_URL_TEST` (0 failed), `cargo xtask arch` (112 rules, 39
crates), `cargo xtask arch-probes` (140 refused, 29 allowed, 0 failed) and `cargo deny check` pass.

| Blocker (crate / feature)                                                               | Why it breaks                                                                                                                                                                                         | Fix in the spike                                                                                                                                                                                                                       |
| --------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tokio` `full` (workspace pin)                                                          | `net` → mio, refuses wasm32-unknown-unknown. Feature unification means any `tokio.workspace = true` re-enables it.                                                                                    | Workspace pin narrowed to `default-features = false, ["sync", "macros", "rt", "time"]`; `database` adds `full` under `cfg(not(target_arch = "wasm32"))`, which every native build reaches, so native features are unchanged.           |
| `axum` default features                                                                 | `tokio` feature → `tokio/net` → mio.                                                                                                                                                                  | Workspace pin `default-features = false` + `form, json, matched-path, original-uri, query, tracing`; `platform-infra` adds `http1, tokio, tower-log` natively (its tests `axum::serve`).                                               |
| `deadpool-postgres`                                                                     | Spawns each connection with `tokio::spawn` and its `Connect` hook returns a tokio `JoinHandle`; needs tokio-postgres' `runtime` (net). No tokio runtime exists in a Worker.                           | Native keeps deadpool-postgres unchanged. On wasm, `database` uses `deadpool`'s generic `managed` pool (no runtime feature) over a `Connect` trait the platform implements: one `tokio_postgres::Client` per call, max 2 (Hyperdrive). |
| `tokio-postgres` default `runtime`                                                      | `tokio/net`.                                                                                                                                                                                          | wasm: `default-features = false` + `js` (getrandom for SCRAM). Connection is `Config::connect_raw(worker::Socket, PassthroughTls)`, driven by `spawn_local`.                                                                           |
| `rustls` / `ring` / `tokio-postgres-rustls` / `webpki-roots`                            | TLS to the origin; ring needs a wasm C toolchain.                                                                                                                                                     | Native-only. Hyperdrive terminates TLS, so the Worker's leg is plaintext (as ADR-0035 in TS).                                                                                                                                          |
| `reqwest` (issuer transport, mailpit, OTLP exporter)                                    | Its wasm backend compiles but its futures are `!Send`, which no `#[async_trait]` (`Send`) port can return.                                                                                            | `ReqwestIssuerTransport`, `MailpitMailer`, `mailer_live` and `observability` are native-only. The Worker supplies `IssuerTransport` over the `IDENTITY` `Fetcher` (wrapped in `SendFuture`).                                           |
| `opentelemetry-otlp` / `opentelemetry_sdk` (`rt-tokio`) / `tracing-subscriber` in infra | Export loop on a tokio runtime, `spawn_blocking` on shutdown.                                                                                                                                         | Native-only. The Worker logs `tracing` through a `MakeWriter` to `console.log` (Workers Logs). `cqrs`'s `tracing-opentelemetry` use (span attributes only) compiles and is a no-op.                                                    |
| `tokio::task::JoinSet` in `ExecutionContext`                                            | `spawn` panics with no runtime.                                                                                                                                                                       | wasm variant: `wait_until` queues boxed futures, `drain` joins them; the Worker hands `drain` to `ctx.wait_until` after the response — what the TS `background` array does.                                                            |
| `tokio::spawn` in `unit-of-work`'s `run_after_commit`                                   | **Compiled fine and panicked at runtime** on the first command with an after-commit event: `panicked at crates/libs/unit-of-work/src/unit_of_work.rs:333:19`, then `Reinitializing Wasm application`. | wasm: run the deferred reactions inline. workerd does not cancel an invocation's future when the client hangs up, so the spawn's purpose (surviving cancellation) does not apply.                                                      |
| `uuid` (`v4`/`v7`), `getrandom` 0.4 (`rand` 0.10), `time::OffsetDateTime::now_utc`      | No randomness / clock source on wasm32-unknown-unknown (`uuid`: compile error; `now_utc`: panics).                                                                                                    | Features enabled from the spike crate only, unified into the shared graph: `uuid/js`, `getrandom/wasm_js` (0.4), `time/wasm-bindgen`. No shared crate edited.                                                                          |
| `tokio::task_local!` (`database` ambient connection, `unit-of-work` scope)              | —                                                                                                                                                                                                     | **Works as is** (`rt` without a runtime: `LocalKey::scope` is a future wrapper). Proven by the org/invitation flow: commands, ACL queries and the outbox write all joined one transaction.                                             |
| `Config::from_env` (`std::env` is empty on wasm)                                        | —                                                                                                                                                                                                     | No seam: `Config::from_lookup` already exists; the Worker reads `env.var` / `env.secret`, and `DATABASE_URL` from the Hyperdrive binding.                                                                                              |

### `Send` bounds

axum on workers-rs needs `Send` futures, and our ports are `Send + Sync` `#[async_trait]`s. Nothing in
the application is `!Send`; only the platform's JS handles are. workers-rs 0.9 already marks `Env`,
`Queue`, `Hyperdrive` and `Socket` `Send`/`Sync` itself; `Fetcher`, queue `Message`s and JS futures
go through its safe `worker::send::{SendWrapper, SendFuture}`. The `unsafe impl`s live in the
`worker` crate (sound because a Worker isolate is single-threaded). `router.call(request)` with
workers-rs' `HttpRequest` compiles unchanged. **Answer: yes, without `unsafe` in our code.**

### Compiles, but would fail at runtime if used (none wired today)

- `cqrs::deadline` (`tokio::time::timeout`: no timer driver), `cqrs::metrics` (`std::time::Instant::now`
  panics on wasm32-unknown-unknown), `cqrs::SagaRunner` (`tokio::spawn`). The TS library already
  documents sagas as unavailable on Workers. Each needs a cfg seam, or a `Timer`/`Spawner` port fed
  `worker::Delay` / `Date::now`, on the day one is wired in.
- **Panics are not catchable.** wasm32 is `panic = "abort"`, so `cqrs`'s `catch_unwind` →
  `HandlerPanicked` defect does not happen. A panic kills the instance (workers-rs reinitializes the
  wasm; requests in flight on it fail). The workspace's clippy `deny` on `unwrap`/`expect`/`panic`
  limits this to bugs, but the "one defect stays with its own dispatch" guarantee is weaker on Workers.

## 2. The spike crate, running

`crates/platform-worker` (cdylib, workers-rs 0.9). It is an ordinary workspace member whose code
(`#![cfg(target_arch = "wasm32")]`) and dependencies (`[target.'cfg(target_arch = "wasm32")'.dependencies]`)
exist only on wasm32, so native `cargo build/clippy/test --workspace` see an empty crate and stay
unaffected; it is declared in `crates/architecture.toml` and `deny.toml` like `platform-native`. Per invocation (ADR-0035 option A) it builds the
whole application with `app::build_application` over a `Database::connect_with` pool fed by a
`HyperdriveConnect`, an `EventQueue::External(CloudflareDomainEventQueue)` over `DOMAIN_EVENTS`, and
a `ServiceBindingIssuerTransport` over `IDENTITY`; then:

- `fetch`: `router.call(request)`, then `ctx.wait_until(execution_context.drain())`.
- `queue`: `consume_domain_events` (or `report_dead_letters` for `DOMAIN_EVENTS_DEAD_LETTER_QUEUE`).
- `scheduled`: `* * * * *` → `runtime.sweep_outbox(60 s)`; `0 * * * *` → the session purge, which is
  a log line because `crates/jobs` is still empty on this branch (Phase 4).

Build: `worker-build --release` → `build/index.js` (29 KB shim) + `build/index_bg.wasm`:
**5.90 MB, 1.41 MB gzip** with the root workspace's default release profile, **3.94 MB, 1.01 MB gzip**
with `lto = true, opt-level = "z", codegen-units = 1` (measured while the crate was its own workspace;
a root `[profile.release]` would bring it back, at a slower native release build). The paid plan's
limit is 10 MB compressed. Clean release build ≈ 76 s; incremental ≈ 20–36 s.

Run: `alchemy dev src/stack/rust-server.spike.ts` (the file from §3, copied into `packages/infra/src/stack/`) with the identity and web Workers beside it,
against a database `rust_workers_spike` migrated with the Rust migrator (25 migrations) and seeded
with a super-admin, a member and a PAT for each.

| Check                                                                                              | Result                                                                                                                                                                       |
| -------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `GET :3001/users` (bearer PAT, super-admin)                                                        | **200** `{"users":[{"id":"00000000-0000-7000-8000-00000000a001",…}],"page":1,"pageSize":10,"total":1}` from Postgres                                                         |
| `GET :3000/api/users` — web Worker → `SERVER` binding → Rust                                       | **200**, same body                                                                                                                                                           |
| `GET :3001/auth/me` unauthenticated / with PAT                                                     | 401 `{"_tag":"Unauthorized","message":""}` / 200 `{"userId":"…a001","isSuperAdmin":true}`                                                                                    |
| `POST /orgs`, then `POST /orgs/:id/invitations` (member PAT)                                       | 200 / 200. Outbox row `organization.sendInvitationEmail` relayed through `DOMAIN_EVENTS`, **consumed by the Rust `queue` handler**, `platform.event_deliveries` row written. |
| Cron `* * * * *` (Alchemy fires it every minute; also `/cdn-cgi/handler/scheduled?cron=*+*+*+*+*`) | A planted stale outbox row: log `[outbox] swept swept=1`, row relayed, delivered by the queue handler. `0 * * * *` answers 200.                                              |
| `GET /auth/login` (needs the OIDC discovery document)                                              | Reached the identity Worker over `IDENTITY` (its log records the request), which answered 500 because its own local database was not created — not a Rust-side failure.      |

### Per-invocation cost

Caller-side wall time over 300 requests after 30 warm-ups, three runs (two on the size-tuned build, one on the default profile) (workerd exposes no CPU clock, as
in ADR-0035's spike). `/__spike/noop` answers before building anything; `/__spike/build` builds the
whole application (no I/O: the pool opens nothing until a statement) and drops it:

| Arm                                               | p50          | p90          |
| ------------------------------------------------- | ------------ | ------------ |
| noop                                              | 0.29–0.36 ms | 0.39–0.53 ms |
| build application + drop                          | 0.46–0.59 ms | 0.56–0.76 ms |
| `/auth/me`, no credentials (build + route, no DB) | 0.63–1.15 ms | 0.74–2.95 ms |
| `/users` (build + connect + token lookup + query) | 10.9–11.7 ms | 12.0–18.8 ms |

**Building the application costs ≈ 0.2 ms per invocation** (TS: ≈ 1.1 ms). As in TS, the connection
(SCRAM's PBKDF2 included) dominates, and it is paid per invocation either way.

## 3. Declaring it in `packages/infra`

[`rust-server.spike.ts.txt`](rust-server.spike.ts.txt) (dev-only; run as `packages/infra/src/stack/rust-server.spike.ts`, see its header) declares the server Worker exactly as
`serverWorker` does, except for the entry:

```ts
Cloudflare.Worker("server", {
  main: ".../crates/platform-worker/build/index.js",
  bundle: false,                 // worker-build's output is uploaded byte for byte
  crons: [HOURLY, EVERY_MINUTE],
  env: { APP_DB, IDENTITY, DOMAIN_EVENTS, DOMAIN_EVENTS_DEAD_LETTER_QUEUE, … },
});
```

`bundle: false` uploads the entry plus every `*.wasm` beside it as a `CompiledWasm` module (Alchemy's
default module rules, same as Wrangler's `no_bundle`), so no wasm-specific prop is needed. The shim
imports `cloudflare:sockets` and `cloudflare:workers` and uses a source-phase `import source … from
"./index_bg.wasm"`; it needs **no compatibility flag** (`nodejs_compat` is irrelevant to it) and ran
on the stack's default compatibility date. Queue consumers, the DLQ, crons, placement and limits are
unchanged. `alchemy dev` watches the build directory and hot-reloads after `worker-build`.

`alchemy dev` gave it the same bindings, with one difference:

- `SERVER` from web, `DOMAIN_EVENTS` (+ consumer, DLQ), `IDENTITY` and the crons behave as deployed.
- **`APP_DB` under `alchemy dev` is a plain object**, not workerd's `Hyperdrive` class, so
  `Env::hyperdrive` refuses it (`Binding cannot be cast to the type Hyperdrive from Object`). The
  Worker reads `connectionString` by reflection when the typed accessor fails (what the TS server
  does anyway) and opens its own socket to the host/port it names. Deployed, the typed path is taken.

Production wiring would replace `SERVER_WORKER_ENTRY` with the build output, add `bundle: false`, and
make `worker-build --release` a step before `alchemy deploy` (and before `alchemy dev`/`test:workers`).

## 4. Recommendation

**(A): Workers via workers-rs as the production platform**, keeping today's shape (ADR-0035/0038/0039).
Keep the tests native (`test-support` composes `app` over tokio + deadpool); `platform-native` is not
needed as a production host. Port `packages/infra/smoke` to the Rust build so `test:workers` proves the
wasm bundle the way it proves the TS one. See the ADR draft for costs, risks and the B alternative.

### The seams, exactly

| Crate / file                                                                          | Seam                                                                                                                                                                                                                    |
| ------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Cargo.toml` (workspace)                                                              | `tokio` pin narrowed (`sync, macros, rt, time`, no defaults); `axum` pin without defaults; `crates/platform-worker` added to `members`.                                                                                 |
| `crates/database/Cargo.toml`                                                          | Target-split deps: natively `deadpool-postgres`, `rustls`, `tokio` `full`, `tokio-postgres` (default), `tokio-postgres-rustls`, `webpki-roots`; on wasm `deadpool` (`managed`) and `tokio-postgres` (`js`, no runtime). |
| `crates/database/src/connection.rs` (new)                                             | `Pool`/`Pooled`/`PoolError`/`prepare`/`discard`/`map_backend_error` per target; wasm adds `Connect`, `ConnectFuture`, `ConnectError` and the deadpool `Manager`.                                                        |
| `crates/database/src/{client,scope,error,lib,config}.rs`                              | `Database::connect` + TLS native-only, `Database::connect_with(config, Arc<dyn Connect>)` wasm-only; statements run on `Pooled`; `testing` and two URL helpers native-only.                                             |
| `crates/platform-infra/Cargo.toml`                                                    | `reqwest`, `opentelemetry-otlp`, `opentelemetry_sdk`, `tracing-subscriber`, axum's server features native-only.                                                                                                         |
| `crates/platform-infra/src/{lib.rs, email/mod.rs, runtime/{mod,issuer_transport}.rs}` | `observability`, `MailpitMailer`, `mailer_live`, `ReqwestIssuerTransport` native-only.                                                                                                                                  |
| `crates/platform-infra/src/runtime/execution_context.rs`                              | wasm variant: queued futures, joined by `drain`.                                                                                                                                                                        |
| `crates/libs/unit-of-work/src/unit_of_work.rs`                                        | `run_after_commit` inline on wasm.                                                                                                                                                                                      |

Plus the policy files that declare the new crate: `crates/architecture.toml` (a `platform-worker`
crate kind; `deadpool` on `database`'s allowlist), `deny.toml` (`platform-worker` and `worker` as
wrappers of `axum` and `tokio-postgres`), and the probe fixture `xtask/fixtures/workspace`
(a `platform-worker` stub). Diff to shared crates: 15 files, +126/−20.

### Still to do for production (not in the spike)

- Mail: a `send_email` binding adapter and a Mailpit adapter over `worker::Fetch`, behind
  `kernel::ports::Mailer`, wrapped in `DailyCappedMailer` (the TS server has both).
- Billing (not ported yet): give the hand-rolled Stripe client an HTTP port shaped like
  `IssuerTransport` so the Worker can pass `worker::Fetch`; webhook HMAC (`hmac`/`sha2`) is pure Rust.
- `jobs::purge_expired_sessions` once Phase 4 writes it.
- Tracing to Jaeger under `alchemy dev` (an OTLP/HTTP exporter over `worker::Fetch`) if wanted;
  deployed stages already rely on Workers Observability.
- A `Timer` seam before `cqrs::deadline`/`metrics` are used, and a lint or arch rule that keeps
  `tokio::spawn`/`std::time::Instant` out of code reachable from the Worker.
- CI: `rustup target add wasm32-unknown-unknown`, `cargo install worker-build --locked`, cache.
