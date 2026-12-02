# `database`

The server half of `@org/database`: the pooled `tokio-postgres` client, explicit row decoding (`rows`, `maybe_row`, `row`, `exec`), the `DatabaseError`/`DatabaseUnavailable` vocabulary, the migrations as SQL files and the migrator. The only crate that names the Postgres driver.
