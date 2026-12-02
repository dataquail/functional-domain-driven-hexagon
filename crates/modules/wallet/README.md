# The wallet module

The port of `packages/server/src/modules/wallet/`: one wallet per organization, created when the
organization is. It has no HTTP surface, no queries and no peer surface.

| Crate                   | What it holds                                                                         |
| ----------------------- | ------------------------------------------------------------------------------------- |
| `wallet-domain`         | the `wallet` aggregate (`create`, `credit`, `debit`), its events and errors, the port |
| `wallet-application`    | `CreateWalletCommand`, idempotent: a duplicate is a no-op that publishes nothing      |
| `wallet-infrastructure` | the `wallet.wallets` repository and its fake                                          |
| `wallet-interface`      | the organization event adapter                                                        |
| `wallet-module`         | `WalletModule::new(runtime, clock, crypto)`                                           |
| `wallet-imports`        | `organization_access_domain_events`                                                   |

## The organization event adapter

`OrganizationCreated` is subscribed **in the publisher's transaction** (`subscribe`, not
`subscribe_after_commit`): `CreateWalletCommand` runs as a savepoint inside the organization's
unit of work, so the wallet commits with the organization and a wallet that cannot be created
rolls the organization back. A declared failure (`PersistenceUnavailable`) is demoted to a defect,
so that path answers 500, as in the TypeScript. The adapter dispatches through the module's own
dispatcher, because the app's bus is built after the modules.

## Amounts are `f64`

A TypeScript amount is a JavaScript number, and the ops reject NaN, infinities, zero and negative
amounts, so the domain carries `f64`. Events and errors encode a whole amount as `JSON.stringify`
does (`100`, not `100.0`). The column is a `bigint`: the mapper refuses a balance with a fraction
or past the `bigint` range, which the repository turns into a defect (the TypeScript insert dies
on Postgres's own refusal).
