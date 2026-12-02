# `unit-of-work`

The Rust counterpart of `@effect-server-utils/unit-of-work`: the `TransactionDriver` port, `with_unit_of_work` with savepoints for nested runs, the ambient `DeferralSink` that collects after-commit events, and a `testing` module with the pass-through unit of work used by use-case tests.
