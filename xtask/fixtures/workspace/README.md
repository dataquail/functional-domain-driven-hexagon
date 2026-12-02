# Architecture fixture

A minimal workspace with one of each stereotype, used by `cargo xtask arch-probes` as the allowed
baseline and mutated once per probe. It is never built: the probes read it through `cargo metadata`,
the walk and the parser. `vendor/` holds path stubs standing in for registry crates (outside the
workspace members), so cargo-deny's bans can be exercised offline.
