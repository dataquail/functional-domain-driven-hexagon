# `cqrs-core`

The runtime-free half of `cqrs`: the `Event` trait (serde + `TAG`), and `Failure<E>` / `Defect` /
`DefectMessage` / `HandlerPanicked` — the channel a dispatch and a domain port fail with. It depends on
`serde` alone, so a domain crate can implement `Event` (through `kernel`) without tokio,
OpenTelemetry or the buses beneath it. `cqrs` re-exports them unchanged (`cqrs::Event`, `cqrs::Failure`, …), so each has one identity
whichever path names it.
