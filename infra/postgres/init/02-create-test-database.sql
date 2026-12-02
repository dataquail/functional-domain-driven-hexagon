-- Peer database for the integration suites (Rust `*_integration_test.rs` and identity read
-- DATABASE_URL_TEST). Init scripts only fire on a brand-new data directory;
-- migrations are applied separately, via `pnpm db:migrate:test`.
CREATE DATABASE "effect-monorepo-test";
