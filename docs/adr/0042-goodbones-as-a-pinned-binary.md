# ADR-0042: The architecture check as a pinned binary

- Status: Accepted
- Date: 2026-12-22
- Amended: 2026-12-26 — goodbones 0.4.0 judges JavaScript and declaration files, reads a Svelte `<script>` tag with a `>` in an attribute, and fails on a file it cannot parse.
- Amends: ADR-0025 (oxlint no longer runs the architecture policy), ADR-0029 (the engine is a released binary, not npm packages), ADR-0028 (the edge table is a data file).

## Context and Problem Statement

The architecture policy ran twice: as an oxlint plugin inside `pnpm lint`, and as the `architecture` command. goodbones 0.2.0 replaced both with one Rust binary, published as a GitHub release, and dropped the npm packages and the oxlint plugin. The npm versions this repository pinned get no more fixes.

Three things here depended on what went away. The pre-commit hook enforced the policy only through the plugin. `lint:edges` imported the engine's internals from `@goodbones/core`. `lint:rules` proved the policy's wiring by reading oxlint's findings.

## Decision

Install the released binary and make `goodbones check packages` the only gate for the architecture policy.

- **Install.** goodbones' own `install.sh` is committed unchanged as `scripts/install-goodbones.sh`. `prepare` runs it with an exact version into `node_modules/.bin`, so the `package.json` scripts find the command by name. The script checks the archive's SHA-256 and does nothing when that version is already there.
- **Only jobs that need it download it.** `prepare` skips the install when `SKIP_GOODBONES` is set. The CI `setup` action sets it unless a job passes `goodbones: "true"`, which only Lint does. A failed download therefore cannot stop a deploy, a preview or the kill switch.
- **Pre-commit.** `pnpm lint:architecture` runs on its own line after `lint-staged`. It judges all of `packages/`, whatever is staged. As a `lint-staged` task it would miss a commit that only deletes files.
- **Expectations are data.** `architecture.test.yaml` replaces `scripts/architecture-edges.mjs`, and `lint:edges` runs `goodbones test`. Each refusal names the rule that refuses it.
- **Probes stay in `scripts/lint-rule-probes.mjs`.** `goodbones test` judges imports and graphs only. It cannot state a members, surface or structure rule, an unresolved import, or a real `.svelte` file, so those violations are still planted, and one `goodbones check` run judges them.
- **Script names stay.** `lint:architecture`, `lint:edges` and `architecture:*` name what this repository asks, not the tool that answers.

### Consequences

- The binary and the npm **command** it replaced gave byte-identical `check`, `conformance`, `coverage` and `campaigns` output on the commit this started from, and identical `check --json` with 27 planted violations. That compares one command with the other. It says nothing about the oxlint plugin, which judged files neither command walks.
- **Coverage is lost with the plugin.** goodbones walks the TypeScript, JavaScript and `.svelte` files under `packages/`. These are not held to the policy:
  - A `.js`, `.jsx`, `.mjs`, `.cjs`, `.d.ts`, `.d.mts` or `.d.cts` file that a committed `.gitignore` names, since a compiler writes such files beside their sources. Any pattern counts: the root's names such files under `packages/*/src/`, and whole folders at any depth, such as `tmp/`, `test-results/` and `.svelte-kit/`. One force-added there is tracked and still not judged. An extensionless import also resolves to an ignored `.d.ts`, so one left behind by a deleted source keeps the import from being reported as unresolved, which 0.2.0 did ([goodbones#335](https://github.com/dataquail/goodbones/issues/335)).
  - Any file in a folder named `build`, `dist`, `coverage`, `.next` or `storybook-static`, at any depth. goodbones never enters one, and does not say so ([goodbones#330](https://github.com/dataquail/goodbones/issues/330)). Here oxlint already ignored `build` and `dist`, and git ignores all but `.next`, so what `pnpm lint` loses is `.next`, plus a file force-added in `coverage` or `storybook-static` at commit time. No tracked file is in such a folder.
  - Files outside `packages/`: `scripts/`, `tools/` and the root's own. The plugin held a staged `.ts` file there to the repo-wide `deny` rules and to the unresolved-import error. CI never did, and the roots stay `packages`.
- Amended 2026-12-26: under 0.2.0 no `.js`, `.mjs`, `.jsx` or `.d.ts` file was judged ([goodbones#317](https://github.com/dataquail/goodbones/issues/317)), nor the script of a component whose `<script>` tag held a `>` inside an attribute ([goodbones#180](https://github.com/dataquail/goodbones/issues/180)). Both are now.
- A file goodbones cannot parse fails the check and is named, whichever rules select it. 0.2.0 left its imports unread and said nothing.
- The hook judges the working tree, not the index. A violation that is staged but already fixed in the working tree is committed, and CI's Lint job refuses it. An unstaged violation blocks a clean commit.
- `pnpm lint` no longer reports architecture violations, and the oxlint editor extension no longer shows them. `goodbones-lsp`, installed beside the binary, does, through a generic LSP client.
- Every commit runs the check, which takes about a second.
- An install needs access to GitHub releases, or `SKIP_GOODBONES`. There is no Windows binary; work inside WSL.

### Rejected: let `prepare` tolerate a failed download

An install that succeeds without the gate hides the failure until the first commit or lint job. An explicit variable says which installs do without it.

## References

- ADR-0008, ADR-0027, ADR-0030, ADR-0031 — the policy itself, unchanged here.
- <https://dataquail.github.io/goodbones> — the binary's documentation.
