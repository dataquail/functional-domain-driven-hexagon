# `kernel`

The counterpart of the server's `globals/application`: shared branded ids, the specification
kit, the domain-event vocabulary, the action vocabulary, and the cross-cutting ports that module
crates depend on.

## Two halves, one feature

| Path              | Feature       | What it holds                                                                                                                                                                           |
| ----------------- | ------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `kernel::ddd`     | always        | `UserId`, `OrganizationId`, `InvitationId`; `Specification`/`Spec`/`Field`/`Criteria`; `DomainEvent` (= `cqrs_core::Event`), `Failure`, `Defect`, `PersistenceUnavailable`              |
| `kernel::ports`   | always        | `Action`, `Clock`, `Crypto`                                                                                                                                                             |
| `kernel::ports`   | `application` | `DomainEventBus` (= `cqrs::EventBus`), `Mailer`/`MailMessage`/`MailDeliveryError`, the authz host config (`AppAuthz`, `HasPermissions`, `CurrentUser`, `Forbidden`, `ResourceNotFound`) |
| `kernel::testing` | `testing`     | `FixedClock`, `CryptoFake`; `MailerFake` with `application` too                                                                                                                         |

The default half is domain-safe: it names only `cqrs-core` and `unit-of-work-core` (serde and
thiserror), never a runtime, a bus or a database. **`application` pulls in `cqrs`, `authz` and
`async-trait`.**

**Who may enable `application`:** `<m>-application`, `<m>-infrastructure`, `<m>-interface`,
`platform-infra`, `app`, `platform-native` and `test-support`. A `<m>-domain` crate never
does; it is what keeps the event bus out of a domain port's signature, exactly as
`globals/application/ports/event-bus.ts` sits outside `ddd/`. `testing` belongs in
`[dev-dependencies]` only.

## The port convention

Every port is an `#[async_trait]` trait bound `Send + Sync + 'static`. Each fallible method
returns `Result<T, Failure<E>>`, where `E` is the port's expected error:

```rust
#[async_trait]
pub trait UserRepository: Send + Sync + 'static {
    async fn find_one_by_id(&self, id: UserId) -> Result<Option<UserRoot>, Failure<PersistenceUnavailable>>;
    async fn insert(&self, user: &UserRoot) -> Result<(), Failure<UserRepositoryError>>;
}
```

`Failure::Defect` is the channel for what the TS side does with `Effect.orDie`: a bug or an
unrecoverable driver error. The handler propagates it with `?`, and the bus and the HTTP edge
turn it into a 500. Store a port as `Arc<dyn Port>`. A port whose implementation cannot fail
(`Clock`, `Crypto`) is a plain synchronous trait.

## Placement decisions

- **`AppAuthz` and `CurrentUser` live here, not in `platform-infra`.** They mirror
  `globals/infrastructure/auth/authz.ts`, whose types policies consume. Policies sit in
  application crates, which may not depend on `platform-infra`. The 403/404 mapping of
  `Forbidden`/`ResourceNotFound` belongs to the HTTP edge (`platform_infra::http`).
- **The `Mailer` port lives here.** Infrastructure crates send mail and may not depend on
  `platform-infra`, which owns the transports (log, Mailpit, the daily cap).
- `Specification` keeps a predicate and a `Criteria` tree side by side. The SQL renderer is
  `platform_infra::database::criteria_to_where`.
