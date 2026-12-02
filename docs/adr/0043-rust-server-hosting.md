# ADR-0043: Hosting the Rust server

- Status: Accepted
- Date: 2026-12-02
- Amends: ADR-0035 (the server Worker's entry becomes a workers-rs build), ADR-0041 (Phase 5).

## Context and Problem Statement

ADR-0041 rewrites the server in Rust. ADR-0035 put the TS server in a Cloudflare Worker reached by the
web Worker over a service binding, with Hyperdrive to Neon (ADR-0038), a Cloudflare Queue for
after-commit delivery with a dead-letter queue, two crons (`* * * * *` outbox sweep, `0 * * * *`
session purge), the `IDENTITY` service binding to the identity Worker, and the whole application built
per invocation. The Rust workspace was written for tokio, deadpool-postgres, reqwest and an OTLP
exporter. The question is whether it can keep that shape by compiling to wasm with workers-rs, or
whether it should run as a native binary somewhere else.

## Spike

`docs/rust-rewrite/workers-spike-report.md` records the evidence; `crates/platform-worker` and
`docs/rust-rewrite/rust-server.spike.ts.txt` (the dev stack, run from `packages/infra/src/stack/`) are the spike itself.

- `crates/app` and everything below it compile to `wasm32-unknown-unknown` after narrowing two
  workspace feature pins (`tokio`, `axum`) and six cfg seams in `database`, `platform-infra` and
  `unit-of-work`. No module, `kernel`, `cqrs`, `authz` or `contracts` code changed.
- Under `alchemy dev`, with the identity and web Workers beside it: `GET /users` answers 200 from
  Postgres both directly and through the web Worker's `SERVER` binding; an invitation's outbox row is
  relayed through `DOMAIN_EVENTS` and delivered by the Rust `queue` handler; the cron sweep relays a
  stale row; `IDENTITY` reaches the identity Worker.
- Building the application per invocation costs ≈ 0.2 ms in workerd (TS: ≈ 1.1 ms). The connection
  dominates a request (≈ 11 ms p50 for `/users`), as in TS.
- The bundle is 5.9 MB of wasm, 1.4 MB gzip (3.9 MB / 1.0 MB with LTO and `opt-level = "z"`).
- No `unsafe` in our code: workers-rs' own `Send` impls and its `SendWrapper`/`SendFuture` cover the
  JS handles, and the spike crate keeps `#![forbid(unsafe_code)]`.

## Decision

**(A) The Rust server runs as a Cloudflare Worker built with workers-rs, in the shape ADR-0035
describes.** `crates/platform-worker` becomes the production composition root beside `test-support`:

- **One database client per invocation, through Hyperdrive.** On wasm, `database` pools at most two
  `tokio-postgres` clients the platform connects (`Database::connect_with` over a `Connect`
  implementation: `worker::Socket` to Hyperdrive's host and port, plaintext, `Config::connect_raw`,
  its `Connection` driven by `spawn_local`). Statements are unnamed (`behind_transaction_pooler`).
  Natively, deadpool-postgres and TLS stay exactly as they are.
- **The application is built per invocation** (`app::build_application`), and dropped once the
  response is sent and `ExecutionContext::drain` has finished under `waitUntil`.
- **No tokio runtime in the Worker.** tokio is used for `sync`, `task_local!` and macros only. Work
  the native build spawns either joins the invocation's `waitUntil` (`ExecutionContext`) or runs
  inline (after-commit reactions, which workerd never cancels).
- **The platform's seams are the existing ports.** `IssuerTransport` over the `IDENTITY` `Fetcher`,
  `DomainEventQueue` over the `DOMAIN_EVENTS` `Queue`, `QueueMessage` over queue messages, `Mailer` over
  the `send_email` binding (Mailpit over `worker::Fetch` locally), `Config::from_lookup` over `env`.
  reqwest, the OTLP exporter and `tracing-subscriber`'s process setup are native-only.
- **Tracing goes to the console** (Workers Logs / Observability), as the TS server does on deployed
  stages; when `OTLP_URL` is set (`alchemy dev` → Jaeger) an invocation's spans are exported as
  OTLP/JSON over `fetch` under `waitUntil`.
- **Outbound HTTP is one port.** `platform-infra`'s `HttpClient` (reqwest natively, `worker::Fetch` or
  a service binding in the Worker) carries Stripe, Mailpit and the identity issuer; an infrastructure
  crate names the port, never an HTTP client.
- **Infra declares the build output.** The server Worker's `main` is `crates/platform-worker/build/index.js`
  with `bundle: false`; Alchemy uploads `index_bg.wasm` beside it as a CompiledWasm module. No
  compatibility flag is needed. `worker-build --release` runs before `alchemy deploy`, `alchemy dev`
  and `pnpm test:workers`. Bindings, queue consumers, crons, placement and limits are unchanged, so the
  web Worker, the identity Worker and the deploy pipeline (ADR-0039) do not change.
- **Tests stay native.** The unit and integration suites run on tokio against docker Postgres through
  `test-support`; `pnpm test:workers` drives the wasm bundle under workerd, as it does the TS one.
  `platform-native` is deleted: no native production binary.

## Consequences

- Shared crates carry `cfg(target_arch = "wasm32")` seams in three places (`database`'s connection
  source, `platform-infra`'s native-only transports and `ExecutionContext`, `unit-of-work`'s
  after-commit drain). Each is a one-function choice between a native and a Worker body; the rest of the
  workspace does not know which platform it is on.
- The workspace's `tokio` and `axum` pins no longer carry `full` / default features; a crate that needs
  a runtime feature asks for it natively. A new dependency that turns `tokio/net` on breaks the wasm
  build, so the wasm check belongs in CI.
- **A panic aborts the instance.** wasm32 is `panic = "abort"`: `cqrs`'s `catch_unwind` does not turn a
  handler's panic into that dispatch's defect, and requests in flight on the instance fail while
  workers-rs reinitializes it. The workspace's clippy `deny`s (`unwrap`, `expect`, `panic`, `unreachable`,
  `indexing_slicing`, `string_slice`) and the xtask's unsuppressible `domain-no-panics` /
  `module-code-no-panics` rules are what keep panics to bugs; a panic hook logs it first.
- `cqrs::deadline` (tokio timer), `cqrs::metrics` (`Instant::now`) and `SagaRunner` (`tokio::spawn`)
  compile but fail at runtime in a Worker. None is wired; each needs a timer or spawner seam before it
  is. Sagas were already unavailable on Workers (ADR-0035).
- `#[event(scheduled)]` always resolves, so the Worker exports `scheduled` by hand in the shape the
  macro expands to, rejecting when a job fails or the cron has none — as the TS handler does.
- Locally, `alchemy dev` binds Hyperdrive as a plain object, so the Worker reads `connectionString` by
  reflection when the typed accessor refuses it.
- CI installs the `wasm32-unknown-unknown` target and `worker-build`; a release build takes about a
  minute.
- Bundle size (1.0–1.4 MB gzip) is well inside the 10 MB paid-plan limit; instantiation is per isolate, not
  per request.

## Alternatives considered

- **(B) A native binary on another host** — e.g. Fly.io or AWS (ECS/Fargate or App Runner) in
  us-east-2 beside Neon, running `platform-native` (tokio + axum + deadpool). It needs no cfg seams and
  keeps `catch_unwind`, timers and sagas. But it changes everything around it: the web Worker's `SERVER`
  service binding becomes a public URL that must be authenticated (shared secret or mTLS) and kept off
  the open internet; Hyperdrive is reachable only from Workers, so the server connects to Neon directly
  (its pooled endpoint, or a pool of its own) and ADR-0038's placement and limits are redone; the
  Cloudflare Queue is consumable outside Workers only over HTTP pull, so delivery either moves in
  process (the in-process queue already exists) or onto a second queue product; crons move into the
  process or the host's scheduler; `IDENTITY` becomes a public call to the identity Worker; and the
  deploy pipeline (ADR-0039) gains a second provider, its secrets, image builds and per-preview
  environments, plus an always-on instance per stage instead of per-request billing. It is the
  fallback if a Workers limit (CPU, memory, a crate that will not compile to wasm) bites.
- **workers-rs with `experimental_tokio`.** Unnecessary: nothing in the application needs a runtime
  once spawns become `waitUntil` work or inline awaits.
- **reqwest's wasm backend behind the ports.** Its futures are `!Send`, which the `Send` async-trait
  ports refuse; `worker::Fetch` in a `SendFuture` is the same fetch without that problem.

## Related

ADR-0007, ADR-0035, ADR-0038, ADR-0039, ADR-0041, ADR-0042.
