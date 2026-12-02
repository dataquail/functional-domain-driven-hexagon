# `database`

The server half of `@org/database`: the pooled `tokio-postgres` client, explicit row decoding,
the `DatabaseError` / `DatabaseUnavailable` vocabulary, the ambient transaction connection, the
migrations as SQL files, the migrator, and the integration-test database. The only crate that
names the Postgres driver; everything a caller needs (`Row`, `ToSql`, `FromSql`, `Type`,
`PgError`) is re-exported from here.

## Client

```rust
let database = Database::connect(&Config::new(url).behind_transaction_pooler(true))?;

let users: Vec<UserRow> = database.rows(r#"SELECT * FROM "user".users"#, &[]).await?;
let user: Option<UserRow> = database.maybe_row(sql, &[&id]).await?;   // → Option, for `ok_or_else`
let (count,): (i64,) = database.row("SELECT count(*) FROM todos.todos", &[]).await?; // none = defect
let affected: u64 = database.exec(sql, &[&id, &email]).await?;
database.batch_execute("TRUNCATE ...").await?;                         // parameterless, simple protocol
```

- **Every result is `Result<_, DatabaseFailure>`**: `Error(DatabaseError)` (permanent:
  `kind` is `UniqueViolation` / `ForeignKeyViolation`, with the constraint name),
  `Unavailable(DatabaseUnavailable)` (transient, maps to 503) or `Defect(DatabaseDefect)` — a
  syntax error, a NOT NULL/CHECK violation, a drifted schema, a row that does not decode, `row`
  matching nothing. A defect is the Effect `die` channel: propagate it into the bus's defect, never
  match on it for control flow. `map_sql_error` / `map_pool_error` are public for adapters that
  hold a raw driver error.
- **Transient** = SQLSTATE class `08`, `53`, `57P`, plus `40001`, `40P01`, `55P03`, `57014`
  (the set Effect's pg driver marks retryable), a connection the server never answered (refused,
  reset, closed), and a pool checkout timeout or closed pool. `Display` reads
  `DatabaseError: <driver message>` / `DatabaseUnavailable: <driver message>`, as in TypeScript.
- **Parameters name their Postgres type** (`SqlParam`, blanket-implemented for every
  `StaticPgType`: `bool`, `i16`–`i64`, `f32`/`f64`, `String`/`&str`, `Uuid`, `OffsetDateTime`,
  `Date`, `Vec<u8>`, `serde_json::Value`, `Vec<Uuid>`/`Vec<String>`/`Vec<i32>`/`Vec<i64>`, and
  `Option` of any of them). That is what lets one statement run unchanged in both modes, and it
  makes an empty array typed: `= ANY($1::uuid[])` with `uuid_array(ids)` / `text_array(..)`.
  `jsonb(&value)` binds any `Serialize` value as `jsonb`.
- **Behind a transaction pooler** (`behind_transaction_pooler(true)`, Hyperdrive) the pool holds
  at most 2 connections and sends every statement unnamed (Parse/Bind/Execute in one round trip,
  `query_typed`), so no named prepared statement has to survive a backend switch. Directly, the
  pool holds 10 and caches named statements per connection (`prepare_typed_cached`). Same types
  either way. `Config::new` reads TLS from the URL's `sslmode` (`require` / `verify-ca` /
  `verify-full`) and verifies the certificate against the webpki roots.
- `rows::*` is the shared read-model kernel: one struct per TypeScript `RowSchemas.*`, ids as
  `Uuid`, timestamps as `OffsetDateTime`, `wallet.balance` as `i64` (no precision loss, unlike
  TS), `event_outbox.payload` as `serde_json::Value`. `impl_from_row!(MyRow { a, b })` writes a
  `FromRow` that reads each field from the column of the same name; `(A,)` and `(A, B)` decode
  positionally.
- **Translating at the port.** `translate_database_errors(failure)` turns a `DatabaseFailure` into
  the port's `Failure<E: From<PersistenceUnavailable>>`: `Unavailable` → `Expected(PersistenceUnavailable)`,
  `Error` and `Defect` → a defect. `translate_persistence_unavailable` hands a `DatabaseError` back
  for a repository that gives it a meaning (`UniqueViolation` → `UserAlreadyExists`). They name
  `cqrs-core` and `unit-of-work-core` only, so an application crate's query uses them directly.
- `identifier("user.users")` → `"user"."users"`, as TypeScript's `sql(name)`.
- Statements inside one transaction are serialised on its connection; concurrency across
  statements belongs outside a transaction.

## The ambient transaction — the seam for `unit-of-work`'s `TransactionDriver`

A transaction is a `ConnectionScope`: one pooled connection plus its savepoint depth, made
ambient to a task with a `tokio::task_local!` that lives **in this crate**. Every statement on a
`Database` first asks `ConnectionScope::current()`; when there is one and it was opened by the
same `Database` (same pool), the statement runs on the scope's connection, otherwise on a pooled
one. Nothing has to opt in — a policy or ACL query resolved during a command joins the command's
transaction, exactly as in TypeScript.

The surface `TransactionDriverLive` (in `platform-infra`) builds on:

| Port operation (`unit-of-work`) | Here                                                                                                                                  |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| is a scope open?                | `database.in_transaction()` — an ambient scope of this database exists                                                                |
| open scope (outermost)          | `database.with_transaction(body)` when none is open: `BEGIN`, `body` runs with the scope ambient, `Ok` → `COMMIT`, `Err` → `ROLLBACK` |
| open nested scope               | the same call when one is open: `SAVEPOINT`, `Ok` → `RELEASE`, `Err` → `ROLLBACK TO` + `RELEASE`                                      |

```rust
pub async fn with_transaction<T, E, F>(&self, body: F) -> Result<Result<T, E>, DatabaseFailure>
where F: Future<Output = Result<T, E>>;
```

The outer `Result` is the transaction's own failure (BEGIN/COMMIT/SAVEPOINT failed, or a
defect); the inner one is `body`'s, returned as it was. The driver maps the outer
`DatabaseFailure::Error` to `TransactionFailed`, `Unavailable` to `PersistenceUnavailable`, and
`Defect` to a defect — what `transaction-driver-live.ts` does. Since the call is depth-aware,
the port's "open scope" and "open nested scope" may both be this one call, as in TypeScript.

For a driver that needs the pieces separately (for example to install a `DeferralSink` beside
the scope), the primitives are public:

```rust
let transaction: Transaction = database.begin().await?;  // BEGIN on a connection of its own
let scope: ConnectionScope = transaction.scope();        // Clone; is_same() compares scopes
transaction.run(future).await;                           // = scope.run(future): ambient for `future`
let savepoint: Savepoint = transaction.savepoint().await?; // or scope.savepoint()
savepoint.release().await?;  /  savepoint.rollback().await?; // innermost first
transaction.commit().await?; /  transaction.rollback().await?;
ConnectionScope::current();                              // the task's ambient scope, if any
```

Semantics the driver can rely on (each pinned by `scope_integration_test.rs`):

- **Dropped unfinished rolls back.** A `Transaction` dropped without commit/rollback — a panic, a
  cancelled future, an aborted task — closes its connection (detached from the pool), so the
  server rolls back. Interruption therefore needs no handling in the driver.
- **A swallowed statement error poisons the commit.** After a statement fails inside the
  transaction (and is not undone by rolling back to a savepoint), `commit()` issues `ROLLBACK` and
  returns the defect `COMMIT rolled back an aborted transaction`, where Postgres would silently
  roll back.
- **A savepoint must be finished.** Dropping a `Savepoint` unreleased breaks its transaction:
  every later statement and the commit are defects (the commit rolls back). Closing one that is
  not innermost, or committing with savepoints open, is a defect too.
- **The task-local does not cross `tokio::spawn`.** A spawned task (an after-commit handler, a
  saga) sees no scope and writes outside the transaction, which is what after-commit delivery
  wants; a driver that must carry the scope into another task passes `transaction.scope()` and
  calls `scope.run(..)` there.
- A scope of another `Database` is ignored, never joined.

This crate depends on no `crates/libs/*`; the port, `with_unit_of_work`, `DeferralSink` and the
event drain belong to `unit-of-work` and the driver.

## Migrations and the migrator

`migrations/NNNN_name.sql` are the TypeScript migrations 0001–0025, statement for statement,
embedded with `include_str!` (`migrator::MIGRATIONS`), so the binary is self-contained.

- `run_migrations(&db)` applies every migration above the recorded high-water mark, in id order,
  in **one** transaction under `LOCK TABLE … IN ACCESS EXCLUSIVE MODE`, and answers the
  `(id, name)`s it applied; a concurrent run that loses the race applies nothing.
- `reset_and_migrate(&db)` drops `MODULE_SCHEMAS` (`user`, `todos`, `wallet`, `auth`,
  `platform`, `organization`, `billing`) and the history table, then migrates.
- **History lives in `public.effect_sql_migrations`**, the TypeScript migrator's own table, with
  its exact columns (`migration_id integer primary key`, `created_at timestamptz default now()`,
  `name text`) and the same ids and names. A database either migrator migrated is up to date for
  the other, so cutover needs no baselining.
- `cargo run -p database --bin migrate -- migrate|reset [--test]` reads `DATABASE_URL`
  (`DATABASE_URL_TEST` with `--test`).

**Schema parity** with the TypeScript migrator: `crates/database/scripts/schema-parity.sh`
recreates two databases, migrates one with `pnpm -F @org/database db:migrate:test` and the other
with the Rust binary, and diffs `pg_dump --schema-only --no-owner --no-privileges` of the module
schemas. It exits non-zero on any difference. The only line it filters besides the dump header is
`ALTER … SET (pg_attver=N)`, a per-creation column stamp this Postgres build writes on every table
regardless of DDL.

## Test database

`database::testing` is what `test-support` will reuse:

- `test_database()` / `test_pooled_database()` read `DATABASE_URL_TEST` and **panic** — the whole
  run fails — when it is unset, unreachable, or names a database without `test`. The first call in
  a process runs `reset_and_migrate` once; each call returns a fresh pool (a pool is bound to the
  runtime that opened its connections, and every `#[tokio::test]` has its own).
- `truncate(&db, &["user.users", …])` — schema-qualified tables only, `CASCADE`.

```bash
cargo test -p database -- --skip _integration_test                         # unit, no DB
DATABASE_URL_TEST=postgres://postgres:postgres@localhost:5432/rust_database_test \
  cargo test -p database -- _integration_test --test-threads=1             # integration
crates/database/scripts/schema-parity.sh                                    # parity
```
