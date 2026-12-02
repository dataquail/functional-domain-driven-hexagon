# Rule: server file taxonomy (layout + test parity)

**Scope:** `crates/` — read before creating any new file kind, test, fake or stereotype. Enforced by `cargo xtask arch` (in `pnpm check:rust`).
**Backing ADRs:** 0008 (architecture enforcement), 0027 (rules as configuration), 0042 (the Rust enforcement).

The taxonomy lives in `crates/architecture.toml`, as data: every rule has an `id`, a didactic
`message` (what to do, not only what is wrong) and a `probe` it must refuse. To add a genuinely
new file kind or stereotype, declare it there — deliberately, not by working around the check.

| Question                                      | Table in `crates/architecture.toml`                                      |
| --------------------------------------------- | ------------------------------------------------------------------------ |
| Which files and subfolders may a folder hold? | `[[folder]]` — a closed set per folder; the most literal pattern wins    |
| Which siblings does this file owe?            | `[[requires]]`                                                           |
| What may the concept name look like?          | `[[naming]]` — snake_case everywhere; `todo/root.rs` declares `TodoRoot` |
| Is every file compiled, every test cfg'd?     | `[[mod_tree]]` — `declared-modules`, `test-modules-are-cfg-test`         |

**Parity.** If you create any of these without its sibling, `cargo xtask arch` fails:

| When you create…                                                           | Write…                                                                                                                    |
| -------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| `domain/src/<subdomain>/root_ops.rs`                                       | `root_ops_test.rs` beside it                                                                                              |
| `domain/src/**/events.rs`                                                  | `events_test.rs` (an event's JSON is what the outbox stores)                                                              |
| `domain/src/**/specification.rs`, `<name>_ops.rs`                          | `specification_test.rs`, `<name>_ops_test.rs`                                                                             |
| `domain/src/domain_services/<name>/domain_service.rs`                      | `domain_service_test.rs`                                                                                                  |
| `application/src/commands/<c>/handler.rs`, `event_handlers/<c>/handler.rs` | `handler_test.rs` (fakes, `RecordingEventBus`, `PassThroughUnitOfWork`)                                                   |
| `application/src/queries/<q>/handler.rs`                                   | `handler_integration_test.rs` (queries read real SQL)                                                                     |
| `application/src/sagas/<s>/saga.rs`                                        | `saga_test.rs`                                                                                                            |
| `interface/src/<protocol>/<e>/endpoint.rs`                                 | `endpoint_integration_test.rs` — `login`/`logout` owe an `endpoint_test.rs` whose header names where their coverage lives |
| `interface/src/<protocol>/<name>_util.rs`                                  | `<name>_util_test.rs`                                                                                                     |
| `interface/src/events/<publisher>/event_adapter.rs`                        | `event_adapter_test.rs`                                                                                                   |
| `domain/src/ports/repositories/<base>_repository.rs`                       | `infrastructure/src/repositories/<base>/{repository_live, repository_fake, repository_live_integration_test}.rs`          |
| `domain/src/ports/clients/<base>_client.rs`                                | `infrastructure/src/clients/<base>/{client_live, client_fake, client_live_test}.rs`                                       |
| `domain/src/ports/acl/<base>_acl.rs`                                       | `infrastructure/src/acl/<base>/{acl_live, acl_fake, acl_live_test}.rs`                                                    |

And the other way round: every `<base>_test.rs` / `<base>_integration_test.rs` in a module needs a
`<base>.rs` beside it to be the test of (`test-has-subject`, `integration-test-has-subject`). A
test module is declared `#[cfg(test)] mod <base>_test;` in its parent; a file no `mod` declares is
never compiled and fails `declared-modules`. The naming conventions are the parity detectors —
don't rename a file to dodge the rule, write the test.

**Layout.** Each stereotype folder admits a closed set of file kinds; an unrecognised file fails,
and so does a stray subfolder (`modules/x/helpers/`, `interface/src/grpc/`). Container folders
(`domain/src/ports/`, `infrastructure/src/`) admit no direct files. This stops convention drift —
the `helpers.rs` in `commands/` that should have been a root op or a named stereotype.

**Crate checks.** Every crate under `crates/` is a workspace member (`workspace-member`) of a
declared kind (`crate-kind-declared`), sets `[lints] workspace = true`, and every target root —
integration tests and bins included — starts `#![forbid(unsafe_code)]`. `no-renamed-workspace-deps`
refuses a `package =` rename, which would change every path the rules read.

**Every rule proves itself.** The xtask runs each rule against its own probe before checking the
tree and stops if one does not refuse it; `cargo xtask arch-probes` plants every probe in a copy of
`xtask/fixtures/workspace` and of the real tree (see `architecture-rules.md`).
