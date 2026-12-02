# Module crates

One folder per bounded context, each holding its `domain`, `application`, `infrastructure`, `interface`, `module` and, where peers exist, `imports`/`exports` crates (see `docs/rust-rewrite/PLAN.md`). This file sits one level down so the workspace glob `crates/modules/*/*` matches something before the first module exists; Cargo refuses a member glob that matches nothing.
