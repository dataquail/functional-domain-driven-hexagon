# `platform-native`

The native host binary: a tokio + axum server that serves the HTTP API, consumes the domain-event queue and runs the cron schedules (outbox sweep, session purge), the process counterpart of `platform/worker/main.ts`.
