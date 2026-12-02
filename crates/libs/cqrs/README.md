# `cqrs`

The Rust counterpart of `@effect-server-utils/cqrs`. Generic: it names no module, no SQL, no HTTP.

## Messages and groups

A command or query is a serde value that implements `Message` — it is its own payload, and it
declares `Side` (`Write` for commands, `Read` for queries), `TAG`, `Success` and `Failure`
(`NoFailure` when it cannot fail in a way its caller handles). `Command` and `Query` are blanket
aliases over the two sides, so a query cannot reach the command bus.

A module declares its group with `command_group!` / `query_group!`, which generate the group
marker (`Group::TAGS`) and a handler-set struct with one required field per message — a missing
handler is a missing struct field, i.e. a compile error, which is the `handlersOf` check:

```rust
cqrs::command_group! {
    pub struct TodoCommandGroup;
    pub struct TodoCommandHandlers { create_todo: CreateTodoCommand, delete_todo: DeleteTodoCommand }
}
let dispatcher = Dispatcher::new(
    handlers_of(TodoCommandHandlers {
        create_todo: handler(move |command| create_todo_handler(deps.clone(), command)),
        delete_todo: handler(move |command| delete_todo_handler(deps.clone(), command)),
    }),
    DispatcherOptions::new()
        .span_attributes(SpanAttributes::new().with(|c: &CreateTodoCommand| vec![("user.id", c.user_id.to_string().into())]))
        .middleware(cqrs::deadline(Duration::from_secs(10))),
);
```

`Dispatcher<G>::execute(m)` accepts only `M: InGroup<G>`. `subset!` declares a narrowed group
(`subset! { pub struct RoleAccessQueries = RoleQueryGroup { FindRoleQuery } }` — naming a message
the parent does not carry does not compile) and `dispatcher.subset::<RoleAccessQueries>()` is the
grant a peer receives.

## Buses and boot completeness

`merge_dispatch_tables([a.table(), b.table()])` fails with `DuplicateDispatchTag`;
`make_command_bus(table, BusOptions::new().declared_in::<TodoCommandGroup>())` fails with
`UnroutableTags`; dispatching a tag the table lacks is a `MissingHandler` defect. `WiringError`
wraps all three for a boot sequence. `bus.execute(m)` returns `Result<M::Success, Failure<M::Failure>>`
where `Failure` is `Expected(E)` or `Defect(Defect)`; a `Defect` carries its cause, so
`defect.downcast_ref::<MissingHandler>()` names the condition. A handler panic is caught
(`catch_unwind`) and becomes a `HandlerPanicked` defect for that dispatch only. A handler runs in
the caller's task (so it sees the caller's task-locals, e.g. the ambient unit of work), and
dropping the dispatch future cancels it.

## Middleware

`Middleware::handle(context, next)` wraps a dispatch, outermost first. It sees `DispatchContext`
(tag, side, extracted attributes) and an opaque `Outcome`; it can only add a defect
(`Outcome::defect`), never produce a value, so it cannot change a message's channels. `Tracing` is
installed by default and outermost: a span with `otel.name = "command.<Tag>"` (or `query.`),
`command.tag`, and the extracted attributes set through `tracing-opentelemetry` (a no-op without an
OTel layer). `deadline(d)` raises `DeadlineExceeded` and drops the handler; `metrics(recorder)`
reports `DispatchMeasurement`s to a host `MetricsRecorder` (names `DISPATCH_TOTAL`,
`DISPATCH_DURATION`).

## Events

`Event` (serde + `TAG`, defined in `cqrs-core` so a domain crate can implement it without this
crate's runtime, and re-exported here unchanged; use `#[serde(tag = "_tag", rename = "…")]` to keep the TS payload shape)
travels as `AnyEvent`. `EventBus::builder().deferral_sink(..).unhandled_failures(..).span_attributes(..).build()`.
`subscribe` runs in the publisher's task and its failure fails the dispatch;
`subscribe_after_commit(name, h)` (name required — durable delivery addresses it) runs after the
sink's boundary completes, each failure logged and reported to `UnhandledFailures`; `stream(tags)`
is a post-commit broadcast. `dispatch` hands events to the `DeferralSink` before any immediate
handler; with no sink it drains the after-commit handlers itself at the end. For durable delivery
`envelop` seals one `Envelope { event_id (v7), tag, handler, occurred_at, payload }` per event per
after-commit subscription, and `deliver(envelope, boundary)` runs exactly the addressed
subscription, failing with `Undeliverable` (`UnknownSubscription` / `UndecodablePayload`) or
`Failed(Defect)`. `Saga::new(name, tags, |events| async {..})` + `SagaRunner::start(&bus, sagas)`
run process managers on their own tasks; a panicking saga is reported, shutdown is not.

## Testing (`features = ["testing"]`)

`testing::check_serializable::<G>().message::<M>()….finish()` round-trips every `Sample` of each
channel through JSON and reports messages of `G` it was not given; `check_event::<E>()`.
`RecordingCommandBus` / `RecordingQueryBus` (records payloads; answers with a programmed
response, else the success decoded from JSON `null`), `RecordingEventBus`, `InMemoryMetrics`.
