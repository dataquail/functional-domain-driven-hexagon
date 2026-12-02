# `platform-infra`

The counterpart of the server's `globals/infrastructure`: the SQL transaction driver, the outbox, delivery and queue Lives behind durable after-commit events, authentication (cookie codec, middleware, authz configuration), mailer adapters, tracing setup, HTTP framework helpers and the typed `Config` read from the environment.
