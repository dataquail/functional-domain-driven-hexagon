# The billing module

The port of `packages/server/src/modules/billing/`: one Stripe subscription per organization,
kept in step with Stripe through its webhooks. It reaches `role` (whether a caller is a
super-admin) and `organization` (whether a caller is a member or an admin), each through an ACL
adapter over that module's published query subset. It publishes nothing, so it has no exports
crate.

| Crate                    | What it holds                                                                                                        |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------- |
| `billing-domain`         | the `subscription` aggregate, the `webhook_event` claim and the Stripe event value objects, the ports                |
| `billing-application`    | 4 commands (start, cancel, sync, ingest a webhook), 1 query and the `billing` policies                               |
| `billing-infrastructure` | two repositories, the `PlatformRoles` and `OrganizationAccess` ACL adapters, the `BillingGateway` live and fake      |
| `billing-interface`      | the `billing` and `billingWebhooks` endpoints, and the Stripe webhook event adapter                                  |
| `billing-module`         | `BillingModule::new(runtime, &RoleModule, &OrganizationModule, BillingEnvironment)`                                  |
| `billing-imports`        | `organization_access_queries`, `role_access_queries`                                                                 |

## The gateway is the composition root's

`BillingGateway` is the one adapter that differs between composition roots: `BillingGatewayLive`
(Stripe's REST API, `STRIPE_SECRET_KEY` / `STRIPE_WEBHOOK_SECRET` / `STRIPE_PRICE_ID_DEFAULT`) in
production, `BillingGatewayFake` under test. The root hands it in as
`ApplicationAdapters::billing_gateway`; `billing-module`'s `platform` publishes both.

`BillingGatewayLive` sends the requests the TypeScript Stripe SDK sent — form-encoded, the secret
key as a bearer token, an `Idempotency-Key` on every POST, no pinned API version — and verifies
`Stripe-Signature` itself: HMAC-SHA256 over `t.payload`, any matching `v1`, a 300-second tolerance,
compared in constant time.

## Webhooks

`POST /webhooks/stripe` is public: the signature is the authentication. The endpoint passes the
raw body and the header to `IngestStripeWebhookCommand`, which verifies outside the transaction,
then claims the event id (a redelivery is a no-op) and emits `StripeWebhookIngested`. The event
adapter reacts in the same transaction: `customer.subscription.created` / `updated` sync the
reported status, `deleted` syncs `canceled`, and invoice and unknown events do nothing.

## Authorization

| Resource  | Scoped by        | `read`                 | `update`                  |
| --------- | ---------------- | ---------------------- | ------------------------- |
| `billing` | `OrganizationId` | super-admin, or member | super-admin, or org admin |

The resolver never answers `ResourceMissing`: the organization id is the whole resource, so an
unknown organization is simply one the caller is not a member of (403).
