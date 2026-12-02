# `unit-of-work-core`

The runtime-free half of `unit-of-work`: `PersistenceUnavailable` and nothing else, on `serde` and
`thiserror` alone, so a domain port can name it (through `kernel`) without tokio or `cqrs`.
`unit-of-work` re-exports it as `unit_of_work::PersistenceUnavailable`.
