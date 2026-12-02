# `test-support`

The test composition root (= server `test-utils`). It names `app`, the platform and the
libraries, never a module's inner crates; a fake one module's tests need lives in that module's
infrastructure crate.

| Module        | What it gives a test                                                                                                         |
| ------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `integration` | `integration_database(&tables)` (= `describeIntegration`), `seed_user` for FK rows                                           |
| `server`      | `ServerSuite::new(&tables)[.as_member()][.seeding_callers()].start()` (= `describeServer`)                                   |
| `client`      | `server.client.endpoint("user", "create").payload(&p).send::<T>()` (= `HttpApiClient.make(Api)`)                             |
| `fakes`       | `FakeAuthenticator`, both caller ids, `FixedClock`, `CryptoFake`, `MailerFake`, the recording buses, `PassThroughUnitOfWork` |

## Integration tests

Plain `#[tokio::test]`s whose file ends in `_integration_test.rs`, so the filter
`-- _integration_test` selects them:

```rust
const SUITE: ServerSuite = ServerSuite::new(&["user.users"]);

#[tokio::test]
async fn returns_404_user_not_found_error_for_unknown_id() {
    let server = SUITE.start().await;
    let error = server.client.endpoint("user", "delete").path("id", Uuid::nil()).send_empty().await.unwrap_err();
    assert!(error.decode::<UserNotFoundError>().is_some());
}
```

- **The server is built per test**, not once per file as in TypeScript: a pool is bound to the
  runtime of the `#[tokio::test]` that opened it. Assembly is in memory, so this costs a pool.
  Before each test the listed tables are truncated (schema-qualified, `CASCADE`) and, with
  `seeding_callers()`, both callers and the super-admin's `super_admin` role are inserted.
- **The application is production's**: `build_application` over the test database, with the
  `FakeAuthenticator`, the system clock and randomness, and the in-process event queue. A
  billing-gateway fake goes in `ApplicationEnvironment::adapters` when billing lands.
- **HTTP is in memory**: `Router::oneshot`, no socket. The client builds the request from
  `contracts::endpoints` (method, path, `:param`s), form-encodes the query and JSON-encodes the
  payload. `send::<T>()` decodes a 200; `ErrorResponse::decode::<E>()` checks status and `_tag`.
- Seed through production paths (another endpoint, the buses, a live repository), not raw SQL,
  except for an FK row another module owns (`seed_user`).

```bash
DATABASE_URL_TEST=postgres://postgres:postgres@localhost:5432/<name>_test \
  cargo test --workspace --all-features -- _integration_test --test-threads=1
```
