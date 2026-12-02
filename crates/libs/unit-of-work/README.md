# `unit-of-work`

`PersistenceUnavailable` lives in `unit-of-work-core` (serde + thiserror only) so a domain crate can
name it without this crate's runtime; it is re-exported here unchanged.

The Rust counterpart of `@effect-server-utils/unit-of-work`. It depends on `cqrs` (as the TS
package peers on `@effect-server-utils/cqrs`): it implements cqrs's `DeferralSink`, and `cqrs`
knows nothing about transactions.

## The boundary

A host supplies one `TransactionDriver` (`begin` / `commit` / `rollback` / `savepoint(depth)` /
`release_savepoint(depth)` / `rollback_to_savepoint(depth)` over an opaque `Handle`). No SQL lives
here. A provided `enter(handle, body)` runs the outermost scope's body (default: awaits it); a
host whose data access reads an ambient of its own installs it there — `platform-infra`'s
`TransactionDriverLive` makes the `database` crate's `ConnectionScope` ambient, so every statement
in the body joins the transaction. Nested scopes run inside that body. A driver that drops the body
unrun fails the boundary with `TransactionFailed`. `UnitOfWork::new(driver)` (= `makeUnitOfWork`) builds the boundary; the open scope is ambient
through a `tokio::task_local!`, so `ambient_handle::<H>()` gives the host's data access the open
transaction and `in_unit_of_work()` says whether one is open. "Is one open" is answered from the
task-local, not by the driver.

`uow.with_unit_of_work(fut)` / `fut.with_unit_of_work(&uow)` / `with_unit_of_work(&uow, fut)` take
a use case's `Result<T, Failure<E>>` and keep its channels: `TransactionFailed` and a panic become
defects, `PersistenceUnavailable` becomes `E::from(..)` (so `E: From<PersistenceUnavailable>`). A
call inside an open scope opens a savepoint; a caught nested failure rolls back only the savepoint
and the events it buffered. `uow.run(fut)` is the escape hatch: `Result<T, RunError<E>>`. Dropping
the future mid-body rolls back (on a spawned task); a nested scope dropped mid-flight makes the
outer commit refuse.

## Events after commit

Build the bus with `uow.event_bus_builder()` (or `.deferral_sink(uow.deferral_sink())`). Dispatch
with no scope open is the `EventDispatchedOutsideUnitOfWork` defect. After the outermost commit the
deferred work runs on a task of its own (so a caller hanging up cannot cancel it), each
after-commit reaction in a unit of work of its own; a failed scope discards it.
`UnitOfWork::durable(driver, transport)` (= `make_durable_unit_of_work`) instead seals envelopes and
`DurableTransport::enqueue`s them inside the transaction, `flush`es them after commit (a flush
failure is reported as `after-commit-flush`, never fails the publisher), then broadcasts to
streams. `deliver_once(&bus, &uow, &ledger, &envelope)` runs one envelope's subscription in its own
unit of work behind a `DeliveryLedger::claim` and returns `DeliveryOutcome::{Delivered,
AlreadyDelivered, UnknownSubscription, UndecodablePayload, Failed(Defect)}` (`should_ack()` is
false only for `Failed`). The SQL outbox / ledger Lives belong to `platform-infra`.

## Testing (`features = ["testing"]`)

`PassThroughUnitOfWork` (the real boundary over `InMemoryDriver`, which records `DriverCall`s;
`.event_bus()` gives a bus wired to its sink; derefs to `UnitOfWork`), `FailingDriver`,
`RecordingTransport` (records envelopes with the `Phase` they arrived in), `InMemoryDeliveryLedger`.
