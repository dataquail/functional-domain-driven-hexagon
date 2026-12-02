# auth-infrastructure: the OIDC relying-party client

`src/clients/oidc/client_live.rs` is a hand-rolled authorization-code + PKCE (S256) relying party over the
`IssuerTransport` port, so the same code runs over the network natively and over a service binding
in a Worker. It authenticates with `client_secret_post`, discovers the issuer lazily at
`<issuer>/.well-known/openid-configuration` and caches the document.

The id_token's `iss`, `aud` and `exp` are validated. Its JWS signature is not: the token is
received directly from the token endpoint over the issuer's own channel, which OIDC Core 1.0
§3.1.3.7 (item 6) allows in place of signature validation. No `nonce` is sent or checked, matching
the TypeScript server; the `state` parameter and PKCE bind the callback to the browser that
started it.
