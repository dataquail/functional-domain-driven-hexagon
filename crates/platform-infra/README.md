# `platform-infra`

The counterpart of the server's `globals/infrastructure`. An application, interface or
composition crate builds on these modules:

| Module          | What it gives                                                                                                                                              |
| --------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `config`        | `Config::from_env()`: every env name and default of `env-vars.ts`, all problems reported at once; `Redacted` secrets                                       |
| `database`      | `TransactionDriverLive` (joins the ambient connection via `TransactionDriver::enter`), `criteria_to_where`; re-exports `database`'s error translation      |
| `events`        | `OutboxTransportLive`, `DeliveryLedgerLive`, `DomainEventQueue` + `InProcessDomainEventQueueLive`, Cloudflare batching, `sweep_outbox`, the queue consumer |
| `cqrs_runtime`  | `CqrsRuntime`: the durable unit of work, the one event bus, `UnhandledFailures`, and `command_bus`/`query_bus` over the modules' tables                    |
| `auth`          | `CookieCodec`, the `Authenticator`/`CredentialResolver` seam, the `Caller` extractor, re-exports of the authz host config                                  |
| `email`         | `LogMailer`, `MailpitMailer`, `DailyCappedMailer`, `mailer_live` (refuses `MAILER=cloudflare`)                                                             |
| `http`          | `route`, `api_router`, `Path`/`Query`/`Payload`, `ApiJson`/`EmptyBody`, `HttpFailure`, `recover_persistence_unavailable`                                   |
| `observability` | `init_tracing`: JSON logs, plus OTLP/HTTP when `OTLP_URL` is set; service `effect-monorepo-server`                                                         |
| `runtime`       | `ExecutionContext` (`wait_until` + `drain`), `IssuerTransport` (no redirects followed), the absent `EmailBinding`, `SystemClock`, `SystemCrypto`           |
| `testing`       | `FakeAuthenticator::{super_admin, member}` (`…0001`, `…0002`), plus `kernel`'s fakes (`testing` feature)                                                   |

## Writing an endpoint

An endpoint is a handler whose extractors are, in order: `Caller`, `Path`, `Query`, `State`,
and `Payload` last. It returns `Result<ApiJson<T> | EmptyBody, HttpFailure>`. It is mounted with
`route` under the contract's declaration and the TS span label:

```rust
async fn create_todo(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    State(state): State<AppState>,
    Payload(payload): Payload<CreateTodoPayload>,
) -> Result<ApiJson<Todo>, HttpFailure> {
    state.permissions.has_scoped_permissions::<Organization>(&caller, Action::Update, &params.org_id).await?;
    let todo = state
        .commands
        .execute(CreateTodoCommand { /* … */ })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, |error| match error {
            CreateTodoError::Unavailable(e) => HttpFailure::declared(&recover_persistence_unavailable(e)),
        }))?;
    Ok(ApiJson(todo.into()))
}

let router = route(Router::new(), endpoint("todos", "create")?, "TodosLive.create", create_todo);
let app = api_router(router).with_state(state); // AppState: FromRef -> Arc<dyn Authenticator>
```

What the wire then looks like is pinned by `src/http/example_endpoint_test.rs`:

- **Declared errors.** A declared error (`HttpFailure::declared(&ContractError)`) answers with its
  status and a `{"_tag":…}` JSON body. A tag the endpoint does not declare is logged and
  answered as an empty 500, as is a defect.
- **Decode failures.** Params, query or payload failing to decode is an empty 400. Another media
  type is a 415 `text/plain` naming it. A path id that is not a UUID is the TS server's empty 500.
- **Auth.** `Caller` fails first: 401 `Unauthorized` with message `""`, or 503 `"Auth store is
unavailable"`. Both are answered whatever the endpoint declares.
- **Unknown routes.** An unknown route, or a known path under another method, is an empty 404.
- **Authorization errors.** `AuthzError<AppAuthz, _>`, `Forbidden`, `ResourceNotFound` and
  `PersistenceUnavailable` convert into `HttpFailure` with `?` (403, 404, 503).

## Composing the runtime

```rust
let runtime = CqrsRuntime::new(database, CqrsRuntimeOptions::default()); // in-process queue
let commands = runtime.command_bus(
    [user_module.command_table(), role_module.command_table()],
    BusOptions::new().declared_in::<UserCommands>().declared_in::<RoleCommands>(),
)?;
```

Subscribe every after-commit handler on `runtime.event_bus()` before the first dispatch. With
`EventQueue::InProcess`, a relayed envelope is delivered right after commit. Each delivery is
gated by the ledger and runs in its own unit of work. With `EventQueue::External`, the platform
consumes the queue with `consume_domain_events`. The `* * * * *` cron calls
`runtime.sweep_outbox(stale_after)`.

## Tests

`cargo test -p platform-infra -- --skip _integration_test` needs nothing else running. The
integration tests need Postgres and must run serially, because they share tables:

```bash
DATABASE_URL_TEST=postgres://postgres:postgres@localhost:5432/rust_platform_test \
  cargo test -p platform-infra -- _integration_test --test-threads=1
```

## What a module crate may name

A module's infrastructure crate depends on this crate for `database::criteria_to_where` (a
specification's WHERE). Its `*_live` / `*Live` adapters are wired at the composition roots only
(`lives-only-at-composition-roots`), and so are `SystemClock` / `SystemCrypto`. The error
translation (`translate_database_errors`, `translate_persistence_unavailable`) lives in `database`,
so a query in an application crate reaches it without this crate; it is re-exported here.
