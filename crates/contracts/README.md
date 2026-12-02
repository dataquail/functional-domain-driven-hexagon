# `contracts`

A Rust mirror of the wire types `packages/contracts` declares: request and response bodies, branded ids and contract errors, serialized byte-compatibly with the TypeScript clients. No HTTP framework: plain serde types, an `ApiError` trait, the decode helpers and the `ENDPOINTS` table a router is built from.

## The wire, as Effect 4.0.2 `HttpApiBuilder` serves it

Every rule below is pinned by a probe in `golden/fixtures/wire.json`, recorded from the TS contracts served by a stub `HttpApiBuilder.layer`.

- **Order.** Route → the endpoint's middleware (`UserAuthMiddleware`) → path params → query → payload media type → payload. A request with no credential is a `401` however malformed it is.
- **Success.** `200` always. A body is `application/json`, encoded in schema field order; a `Schema.Void` success is an empty body with no `Content-Type` (`Endpoint::success_body`).
- **Declared error.** Its `httpApiStatus`, `application/json`, `{"_tag": …, <fields in declaration order>}`. `message` is always present: a generic error built without one encodes `"message":""`.
- **Decode failure** (params, query, payload, a body that is empty or not JSON, a JSON array where an object is expected). An empty `400`, no `Content-Type`.
- **Unsupported media type.** For an endpoint with a payload only: `415` `text/plain` `Unsupported content-type: <type>`, the type lowercased with parameters dropped; an absent header means `application/json`. An endpoint without a payload ignores the body.
- **Defect, or an undeclared typed failure.** An empty `500`, no `Content-Type`.
- **Unknown route, or a known path with another method.** An empty `404`.
- **Optional keys.** Absent and `null` both decode as absent; unknown keys are ignored everywhere (no `deny_unknown_fields`). `Schema.NullOr` keys are required and may be `null`.
- **DateTimeUtc.** `Date.prototype.toISOString()`: `YYYY-MM-DDTHH:mm:ss.sssZ`, always three fraction digits.
- **Numbers.** `Schema.Int` is `Number.isSafeInteger`, so `30.0` and `1e3` are integers. `NumberFromString` is `Number(string)`: trimmed, `""` is `0`, `0x`/`0o`/`0b`, `+3`, `.5e1` and `5.` all parse.
- **Strings.** Lengths are UTF-16 code units. `Schema.Trim` is `String.prototype.trim` (it trims U+FEFF, not U+0085).
- **Query.** Form-urlencoded (`+` is a space); a repeated key is a decode failure; `includeDeleted` is the literal `"true"`/`"false"`, and only `"true"` includes the deleted.
- **Path params** are percent-decoded (`%2F` is `/`, `+` stays `+`). The TS id brands accept any string, so a non-UUID id reaches SQL and fails there; here it is `DecodeFailure::MalformedId`, which answers the TS server's empty `500`.

## Regenerating the fixtures

`pnpm contracts:golden` re-encodes every sample through the TS schemas into `golden/fixtures/`, re-runs the wire probes, and writes `golden/openapi.json` (`OpenApi.fromApi` of the served `Api`). A second run produces no diff. `cargo test -p contracts` holds the Rust types to them.
