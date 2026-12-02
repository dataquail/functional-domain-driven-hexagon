# Rule: architecture rules (the manifest)

**Scope:** the whole repo — read before adding, changing, or removing an architectural check.
**Backing ADRs:** 0008 (architecture enforcement), 0025 (oxlint as the linter), 0027 (architecture rules as configuration), 0028 (the manifest), 0029 (the engine as a dependency), 0030 (surfaces, graph rules and ratchets), 0031 (the manifest as YAML, one file per package), 0033 (campaigns), 0042 (the Rust workspace's enforcement).

Two policies, one per language, neither reaching the other:

| Tree                       | Policy                                                       | Engine                                | Gates                                                                                                                       |
| -------------------------- | ------------------------------------------------------------ | ------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| `packages/*` (TS)          | `architecture.yaml` + `packages/<package>/architecture.yaml` | goodbones (oxlint plugin + CLI)       | `pnpm lint`, `lint:rules`, `lint:edges`, `lint:architecture`                                                                |
| `crates/`, `xtask/` (Rust) | `crates/architecture.toml`, `deny.toml`, the crate graph     | `cargo xtask arch`, cargo-deny, rustc | `pnpm lint:rust-architecture`, `lint:rust-probes` (both in `pnpm check:rust`) — see [the Rust section](#the-rust-workspace) |

# The TypeScript packages (goodbones)

Architectural enforcement runs inside `pnpm lint`, from one assembled manifest —
plus the rules only a whole-repository walk can answer, which
`pnpm lint:architecture` evaluates.

| Where                                           | What it owns                                                                                                                      |
| ----------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `architecture.yaml`                             | the repo-wide policy: resolve, aliases, `deny`/`exports`, `graph`, `limits`, `campaigns`, the shared `defs`, and the tree's index |
| `packages/<package>/architecture.yaml`          | that package's node of the tree, beside its own code, with the `defs` only it uses                                                |
| `@goodbones/{core,typescript,cli,oxlint}` (npm) | the engine: lowering, matching, the graph, the anti-vacuity guard; the TS pack (with `.svelte`); the two hosts                    |
| `scripts/lint-rule-probes.mjs`                  | `pnpm lint:rules` — each rule id still fires on a planted violation                                                               |
| `scripts/architecture-edges.mjs`                | `pnpm lint:edges` — the policy still refuses and allows the edges and shapes it should                                            |
| `.architecture-campaigns/<id>.json`             | a campaign's ledger: every place its pattern still occurs, and every time the count was allowed to rise                           |
| `scripts/lint-rules/`                           | the seven hand-rolled `local/*` AST rules that are not boundary rules                                                             |

**The engine is an installed dependency, not source here.** It ships from
`dataquail/goodbones` as independently versioned packages, each pinned to an exact
beta in the root `package.json`: `@goodbones/core` (the manifest schema, the
evaluators, the `Manifest` type the config is annotated with, and the fakes under
`@goodbones/core/testing`), `@goodbones/typescript` (the language pack:
parser-backed facts and `unrs-resolver` resolution, and the script blocks of a
`.svelte` component), `@goodbones/oxlint` (the plugin) and `@goodbones/cli` (the
`architecture` bin). Each host pins the core and the pack exactly, so a pack
release reaches a host only through that host's own release. Both hosts take
`@goodbones/campaigns` (the campaigns family) and `@goodbones/ast-grep` (the
syntax matcher a campaign's `syntax` term and `report` anchors read through) as
optional peers, so the root installs both, which this repo otherwise never names. Its reference
documentation lives with it at <https://dataquail.github.io/goodbones>. This
repo owns the **policy** — the manifest, the probes, the edge table — and nothing
below describes the library. Changing how a rule family behaves means a release
there, not an edit here (ADR-0029).

**One policy, several files, one evaluation.** The manifest is a data file —
`architecture.yaml` at the repo root; the engine discovers exactly one of
`architecture.yaml`, `.yml`, `.json` or `.config.mjs` there and refuses a
repository that has two. Under `tree`, each package's key is
`{ include: packages/<package>/architecture.yaml }`: the file beside the package
holds that one node, and is **replaced whole** — nothing may be written beside
`include`, and there is no merge. The root is therefore the index of the policy:
read its `tree` and you have seen every file that takes part. A package's own
file may carry a `$schema` (the node schema, `architecture-node.schema.json`) and
a top-level `defs`; every file's `defs` share one namespace, and a name defined
twice is refused naming both files. Put a fragment in the narrowest file that
covers all its users — `web-unit-test-file` and `view-file` in web's,
`frontend-test-file` (web _and_ components) in the root. Do **not** split
the _run_ to match: a rule fires when the checker visits the **importing** file,
so a per-package check would silently disarm every rule whose importer lives on
the other side — the repo-wide prohibitions, which must reach every file, and
every `importedBy`. Rules, probes, coverage and the baseline are computed on the
assembled manifest; an error inside an included file is reported as
`packages/web/architecture.yaml:12:5`. One config, one baseline, one
`explain`, one CI step.

The first line of each file names the JSON Schema the engine generates from its
own decoder, so an editor with the YAML language server completes every key and
flags a misspelled one before the loader runs; what the schema does not catch,
the loader reports with the file, line and column. **Quote every glob and every
message**: a bare `*` opens an alias, `@` and a backtick are reserved, `{` opens a
flow mapping, and ` #` starts a comment. Long messages are `>-` folded block
scalars. Prettier formats the files on commit like any other YAML.

## The manifest

It reads like a directory listing. A key ending in `/` is a folder, anything else
is a file, and everything the architecture says about a part of the tree is
written **at that part of the tree**:

```yaml
"features/{feature}/":
  message: "…what this folder admits…"
  children:
    "*.view.svelte":
      use: web-view-file # members: no rune but $props; imports: its ViewModel, the bridge, …
      requires: ["{base}.view-model.ts"]
    "*.view-model.ts":
      requires: ["{base}.view-model.test.ts"]
      members: [{ use: runs-no-effect }]
      imports: { message: "…", external: [effect], allow: ["~/web/services/**", …] }
    "*.view-model.test.ts": { use: web-unit-test-file }
```

| Field        | Question it answers                             |
| ------------ | ----------------------------------------------- |
| `imports`    | what may this reach?                            |
| `importedBy` | who may reach this?                             |
| `members`    | which names may it declare or call?             |
| `surface`    | what may it export?                             |
| `requires`   | which siblings does this file owe?              |
| `children`   | which files and folders does this folder admit? |

Repo-wide statements sit at the top level: `deny` (prohibitions that hold
everywhere), `exports` (who may import a given exported symbol, and in which
binding form), `graph` (cycles, orphans and transitive reach — see below) and
`limits` (the policy's own ratchets) and `campaigns` (migrations in progress, each with a
ledger — see below).

## Reuse: `defs` and `use`

The top-level `defs` map names fragments — a whole node, an `imports` object, an
`importedBy`, or one rule of `members`/`surface`/`exports`/`deny` — and
`{ use: <name> }` anywhere below is replaced by a copy of the fragment before the
manifest is decoded. A key written beside `use` overrides the fragment's key of
the same name **shallowly**: a list replaces the list, it does not merge with it.
That is why every root that adds a default-export exemption repeats
`**/vitest.config.ts` beside its own — and why a fragment that would need a
partial override is two fragments. There is no interpolation and no deep merge
(`include` splits files, `use` shares fragments, and neither merges); a fragment
may itself `use` another, a cycle is refused, and so is a name `defs` does not
contain. The schema admits `use` at node, `imports` and
rule-item positions, not inside an `allow` list — so a shared consumer list is a
whole `importedBy` fragment (`port-consumers`, `acl-port-consumers`), not a list
fragment. Reach for `defs` before a YAML anchor: an error inside a merged key
cannot name its line, and a fragment's can.

## Naming

`children` says which stereotypes a folder admits; `name` says what the concept
name in front of the stereotype may look like — the degree of freedom a taxonomy
alone leaves open, and the one an agent drifts through first. It takes
`"kebab-case"`, `"camelCase"`, `"PascalCase"`, `"snake_case"`, `{ regex, message }`
or `{ like: "{capture}" }`, and it **inherits like `imports`**, so a tier states it
once.

A file's concept name is its basename up to the **first dot** — `todos` in
`todos.repository-live.ts` — not what a `*` matched, which would swallow a
compound stereotype. A folder node's `name` also judges its own segment when its
key declares a capture, which is what refuses a module folder named `Todos_V2`.

`{ like: "{subdomain}" }` on `domain/{subdomain}/*.root.ts` is the cross-reference
the other forms cannot express: a subdomain folder is the aggregate, so `todo/`
holds `todo.root.ts` — a rule the TS server needed and the Rust `root-named-for-subdomain` now
states. This repo declares kebab-case for web, components, cli, mcp and api-client; PascalCase for `contracts/src`
(Effect-style module names); and two regexes carrying a named exception each —
`Database.ts` and `features/__root/`.

## Surface: what a file may export

`surface` is an array on a node; on a folder it covers the subtree, like
`members`. Each entry **selects** export sites — `kinds` (`named`, `default`,
`namespace` for `export *` and `export * as`), `declares` (what the site was
declared as: `function`, `class`, `variable`, `type`, …), `reexport`, `match` —
and makes **exactly one demand** of them: `forbid` (the default when none is
written), `allow`, `convention`, or `count`. `except` lists files under the node
the entry does not apply to, so a framework's exemption is written beside the
rule that grants it rather than in a linter override somewhere else.

What this repo states with it, all under `architecture/surface`:

- **No default exports**, at every root, except where a framework demands one —
  SvelteKit and Vite config, migrations, stories and the Storybook config, vitest
  configs and `globalSetup`. The `no-default-exports` fragment under `defs` is
  the one entry, `use`d per root with that root's own `except` list. It replaced
  `local/prefer-named-exports` and its five overrides.
- **No `export *`** in web's test fixtures, except the fixtures barrel; the
  contracts and components barrels are deliberate and outside the rule.
- **A test exports nothing** — the other half of "nothing imports a test".
- **The stack and a vitest config export only their default** (`@org/infra`).

The server's surface rules (one `*Handler` per handler file, ports declare no
value, the peer-surface naming) are Rust rules now: `[[surface]]` in
`crates/architecture.toml`.

## Patterns

Globs over repo-relative paths, matched against **fully resolved** targets:

|          |                                                        |
| -------- | ------------------------------------------------------ |
| `*`      | part of one path segment                               |
| `**`     | any number of segments; `a/**` matches `a` itself      |
| `{name}` | captures one segment in a key; refers back to it below |
| `[A-Z]`  | a character class, passed through as written           |
| `a \| b` | several patterns sharing one node                      |

A `{capture}` may **not** appear in `importedBy.allow`: that list is matched
against the importing file, while the capture was declared by this file's path.
The compiler refuses it rather than emit an exemption that silently never
matches. A graph rule's globs carry no captures either — "a different module"
is not something they can say.

## Tight by default; laxity is opted into by name

A folder admits only the children it lists; a file may import only what it or an
ancestor allows. Three escape hatches, all greppable:

- **`reset: true`** — stop inheriting ancestors' allowances.
- **`unrestricted: true`** — this tier has no allowlist yet. Required whenever a
  node states `imports` without an `allow`, so an untightened tier is a sentence
  someone wrote rather than a gap nobody noticed.
- **`layout: open`** — this folder does not enumerate its file names. It still
  claims the folder, so the taxonomy root does not fire.

**Prohibitions are the exception.** A `deny` is emitted once over the subtree
that declares it and always accumulates, so no node can make a subtree quieter
than its ancestors. An exemption to a prohibition is declared _by the
prohibition_ (`except`, `matchNot`) — never by the tier escaping it.

## Export restrictions see every binding form

An `exports` restriction speaks to the binding forms its `kinds` lists, default
`["named"]`. Every whole-module form — `import * as`, `export *`,
`export * as`, `import()`, `require()`, `import x = require()` — is the one
`namespace` binding, named `*`, so a rule listing `symbols` cannot also list
`namespace` (there is no name to match) and is refused at load — so fencing a
named export takes two restrictions, one naming the symbols and one refusing the
namespace form that would carry them past it unnamed. The TS server's bus
factories were fenced that way; the one restriction left,
`no-effect-namespace-imports`, refuses a named import off an Effect barrel.

## Graph: the whole repository at once

A per-file rule cannot answer "does anything import this?" or "can this reach
that through three other files?". The top-level `graph` section can:

```yaml
graph:
  cycles: [{ name, message, within, withinNot? }]
  orphans: [{ name, message, within, withinNot?, entry }]
  reach: [{ name, message, from, fromNot?, to, toNot?, via? }]
```

**Only `pnpm lint:architecture` evaluates them.** The plugin sees one file at a
time, so it compiles and probes the graph rules — a vacuous one still refuses to
load and fails `pnpm lint` — but never runs them. A violated graph rule fails
`lint:architecture` alone. That asymmetry is the reason the CLI is a gate in
`check:all` and not a mirror of the linter.

- `no-cycles` covers every package. It overlaps oxlint's `import/no-cycle`, which
  stays on: the oxlint rule is per-file at editor speed, this one has a scope,
  reports each strongly connected component once with a set-stable subject, and
  lands in the baseline.
- `no-orphans` says a file nothing imports is dead, unless it is an **entry**:
  something outside the graph loads it — a test runner by glob, a process by
  `bin`, a framework by convention. Every `entry` is a claim of that shape, listed
  with its reason. Fakes are `withinNot`: the taxonomy owes a fake to its port
  whether or not a test currently takes it. **Do not list a path as an entry to
  make a finding go away** — the first run of this rule found and deleted three
  dead files.
- `reach` states what a tier may reach transitively; `via` names a mediating tier
  a route may step onto. The one rule left, `contracts-reach-nothing`, says
  `@org/contracts` reaches no other package. It fires on a synthetic route in
  `lint:edges` as well. (The server's reach rules — domain and use cases reach no
  adapter — are the Rust crate graph now.)

## Limits: the policy's own ratchets

```yaml
limits:
  unrestricted: 0
  partial: 0
  coverage: { imports: 0.94, structure: 0.79, members: 0.40, surface: 0.94, graph: 1 }
  conformance: { residue: 0, vacant: 0, slack: 4, concentration: 0 }
```

The cutover (ADR-0041) re-measured every number over the 375 files left once the
TS server, jobs and database packages were deleted (they had been 1042):
`unrestricted` 1→0, `imports` 0.96→0.94, `structure` 0.87→0.79, `members`
0.15→0.40, `vacant` 7→0, `slack` 23→4. The server was the most tightly governed
tree, so imports and structure fell with its share of the denominator — not
because a rule was weakened.

The `unrestricted`/`partial` ceilings cap the tiers that say "not tightened yet"; both
adapters check them at load. The `conformance` ceilings are covered below. The floors are the fraction of walked files each family reaches, checked
by `lint:architecture`; set each to what `pnpm architecture:coverage` reports,
rounded **down** to two decimals. Raise a floor when coverage rises; never lower
one to make a red run green — the fix is a rule that reaches the files, or a file
moved under one. `structure` counts **enumerated** folders only; an open folder is
claimed, not policed, and does not count.

## Conformance: what `check` measures but does not gate

`pnpm architecture:conformance` is a measurement, not a gate — it never fails, and
`--against <manifest>` measures the tree against a policy it is not yet held to.
`--json` emits a versioned snapshot (`manifest.sha256` says whether the policy moved;
violations are keyed by fingerprint). Beyond what `check` reports it names five things:

- **residue** — files no family reaches. The coverage floors bound the fraction; this
  lists the files.
- **vacant** — nodes that state an import allowlist and select no walked file: a tier
  declared ahead of its first file, or a pattern that no longer matches anything (a `*.test.ts` node one folder above where the tests live).
  Their allowances are not counted as slack. Delete the stale ones; keep the tiers.
- **slack** — `imports.allow` / `imports.external` entries no import in the tree uses,
  vacant nodes excluded. An entry that arrived through `use` is reported once against
  the fragment, and only when no node granted it uses it. Every line here is a line to
  delete or a decision to write beside the node.
- **concentration** — a fragment entry used at fewer than half the nodes granted it. Not
  slack, but a per-file permission written as a many-node allowance (one test's SDK
  granted to every test tier): the shape of an allowlist widened to make one build green.
  The fix is a narrower node or a fragment per kind, never a wider fragment — which is
  why web has a fragment per test kind and the singleton needs sit at their own node.
- **cycles** — every cycle in the walked graph, inside a `cycles` rule's scope or not.

The first four are held to ceilings in the manifest, `limits.conformance`
(`{ residue, vacant, slack, concentration }`), and `pnpm lint:architecture` fails
"conformance above ceiling" when a count exceeds its line. They ratchet like the coverage
floors: lower a ceiling when the number falls, never raise one to make a red run green.
`pnpm architecture:conformance` prints each measure with its ceiling beside it and says
when a count has fallen enough to lower one. There is no `cycles` ceiling: the `no-cycles`
graph rule already fails `check` on any cycle. `residue` sits at zero; the other three are
ceilings on acknowledged debt, each line of which the conformance report names.

## Campaigns: a migration as an object

A rule says what may never happen. A **campaign** names what the code is moving _away
from_, ledgers every place it still occurs, and refuses to let the count rise unrecorded.
It is declared under the top-level `campaigns` — an `id`, a `why`, a `how` (the message
every hit carries), an `owner`, a `scope`, a `unit` (`file`, `declaration` or `match`), a
`detect` algebra (`all`/`any`/`not` over `path`, `imports`, `exports`, `members`,
`requires`, `content`, `syntax`, `report`, `fn`), `probes` it must fire on and stay silent
on, a `staleAfter`, and an `onComplete`. Its findings are judged against its **ledger**,
`.architecture-campaigns/<id>.json`, never against the baseline.

This repo declares none today; it has run two, and both closed with their pattern made
impossible rather than merely at zero.

**`lint-warnings`** ledgered every oxlint warning `pnpm lint`'s `--quiet` hid, keyed
`file#Declaration#rule#hash(message)`. Its detector ran the lint itself, which needs a
config without the architecture plugin — the plugin runs every report as it loads, so
the report would otherwise run itself without end, and `extends` merges `jsPlugins` and
cannot drop one — so `.oxlintrc.json` was split into a base and a top for the campaign's
life and folded back when it closed. It closed with `pnpm lint` running `--deny-warnings`:
a rule at `"warn"` now fails the lint, and a rule that does not apply is `"off"` in
`.oxlintrc.json` with the reason beside it.

**`effect-diagnostics`** (ADR-0033) ran a `report` term over a script
printing one line per Effect language-service finding, with a regex keeping only the
`message`-severity lines. It closed the same day with every rule it tracked raised to
`"warning"`, and `pnpm check:effect` now fails on a finding at any severity. Since goodbones
beta.10 a `report` term takes a list of commands, runs them concurrently and dedupes across
their outputs, so a campaign over a per-project tool names the commands in the manifest
rather than a fan-out script. What a `report` term costs is worth knowing: the report runs
once per process — the CLI's one `check`, oxlint's one lint run, the editor's one session —
and the plugin runs it as it loads, not lazily, because forking from the linter's process
once its AST buffers are allocated fails with `ENOMEM` on a CI runner (goodbones beta.9).

**The ledger is a burn-down, not a suppression list.** `entries.length` must equal
`initial + Σ regressions.delta − fixed`, and `check` fails on:

- a hit the ledger does not carry — _unrecorded growth_, printed with the campaign's
  `how`. Fix it, or `architecture campaigns allow <id> --reason "<why>"`, which appends a
  regression record naming the author;
- a ledger entry the code no longer produces — _stale_. Run
  `architecture campaigns prune <id>`, which bumps `fixed` and stamps `lastProgress`;
- a campaign with hits and no ledger (`architecture campaigns init <id>`);
- a **complete** campaign declared `onComplete: remove`, until it and its ledger are
  deleted.

A campaign whose `lastProgress` is older than `staleAfter` is **stalled** — a notice in
`check` and the first thing `conformance` prints, never a failure. Roots follow the
subcommand: `architecture campaigns prune <id> packages`.

**Closing one.** Fix a finding, prune its line. When the pattern can no longer occur — for
`effect-diagnostics`, when each rule's count reached zero and it was raised to `"warning"` in
`tsconfig.base.json` so `check:effect` gated it; for `lint-warnings`, when `pnpm lint` fails
on a warning — the campaign is complete, and
`onComplete: remove` makes `check` fail until the campaign and its ledger are deleted. That
deletion rides in the same change as the last fix, since nothing in between is green.

The plugin evaluates campaigns too (`architecture/campaigns`), reporting each unledgered hit
at its position, so the editor shows growth before `check` does; the ledgered ones are
silent. A policy that declares no campaigns gives the rule nothing to report and nothing for
`pnpm lint:rules` to probe; the rule id stays enabled for the next one.

## Every rule proves itself

The manifest compiles to flat rules, each with a probe. Most are generated from
the node's own path: a rule whose globs match nothing, or whose demand nothing
could violate, fails to compile. **The plugin refuses to load if any rule fails
its own probe.**

A generated probe never meets a parser, so a rule about a **declaration shape**
can pass it and read nothing. `members`, `exports` and `surface` therefore accept
an **authored** probe — a snippet parsed at load, out of which the rule must
report a site. `members` takes `probe: { source, name | symbol }`; `surface`
takes `probe: { source }` alone. Web's View and ViewModel rules carry one each,
written as the Svelte script block or the call a ViewModel must not make,
because a `surface` or `members` rule is a family `lint:edges` cannot reach.
When a rule is about what a declaration looks like, write the probe in
that shape, then weaken the probe once and confirm the loader refuses: it reports
`these rules do not report their own probe, so they enforce nothing`.

Two gates back that up, and they answer different questions:

- `pnpm lint:rules` — the **wiring**: the plugin is loaded, each rule id is
  enabled, its globs match, resolution is live. A repo-wide `deny` shares the
  `architecture/imports` id with every allowlist, so its probe also names the
  message it must report. 31 probes, five of them ESLint's (`linter: "eslint"`):
  the Svelte markup rules oxlint cannot see (ADR-0036, ADR-0037).
- `pnpm lint:edges` — the **semantics**: 37 edges with expected verdicts (24
  refused, 13 allowed) and 5 graph shapes with expected reports. The server's 154
  rows left with it; their Rust counterparts are `cargo xtask arch-probes`. The allowed and
  quiet rows matter as much: a policy that refuses everything is as broken as one
  that refuses nothing. A row that changes verdict is either a regression or a
  decision.

## Resolution

`resolve.scopes` maps a file pattern to a language pack and that pack's options —
`{ files, language: typescript, options: { tsconfig } }`, where the tsconfig is
the one whose `paths` resolve the scope. The catch-all scope (`files: ""`) comes last. Those tsconfigs carry
**extensionless** path targets: a mapped target is a template, so `@/x/y.js`
against a `.js`-suffixed mapping looks for `y.js.js`; the resolver maps `.js` to
`.ts` on the specifier itself.

**An unresolved import is a hard lint error**, not a skip — an import nobody can
resolve is an import no rule can police, so failing open would disarm every rule
about that package at once without changing a line of config.

A runtime-provided module with no file on disk — `cloudflare:workers` — is not a
Node builtin, so the resolver cannot see it. `tsconfig.resolve.json` maps it to
its declaration in `@cloudflare/workers-types`, which is the path the
`cloudflare:workers` deny matches; do not list it in `ignoreUnresolved`, which
would skip the edge and the deny with it.

## The CLI, and the baseline

The package ships a second way to ask the same question, and the only way to ask
the graph ones:

```
pnpm lint:architecture              # every family, the graph rules, the coverage floors, the conformance ceilings, the baseline ratchet
pnpm architecture:baseline          # record the violations this repo carries
pnpm architecture:explain <file>    # which rules of every family select this file, and why
pnpm architecture:facts <file>      # what the parser read: edges, bindings, members, calls, exports
pnpm architecture:coverage          # reach per family, and the adoption backlog
pnpm architecture:conformance       # residue, vacancy, slack, concentration, each beside its ceiling — a measurement, never a failure
pnpm architecture:campaigns         # the status table; init / prune / allow take the id, then the root
pnpm exec architecture migrate      # rewrite a .mjs manifest as one architecture.yaml (done; ADR-0031)
```

oxlint's JS plugin API is alpha, and a policy that only one alpha host can
evaluate has a single point of failure. The CLI is a **superset** of the plugin:
it reads TypeScript's syntax tree where the plugin reads oxlint's, the two meet at
the same vocabulary — a specifier, a binding, a member site, an export site — so
both answer to the same core rather than to each other, and it adds the graph.
Parsing is what lets it see the side-effect `import "…"` forms a regex cannot.

`explain` answers "what governs this file?", which a tree answers well and a flat
config badly. `facts` answers the other half — what those rules are evaluated
against — so a rule that "should fire" and does not is one of two mistakes you
can tell apart: the pattern does not select the site, or the site is not a fact
the extractor reads. Write a new `members` or `surface` rule against `facts`
output, not against what you remember a file exporting.

**The baseline is a ratchet, not a suppression list.** `.architecture-baseline.json`
records violations a repository is carrying while it adopts a rule — the
alternative to carrying them is not turning the rule on. Two properties make it
a ratchet:

- Entries are **line-independent fingerprints** (`kind|rule|file|subject`), so an
  entry survives edits to the file it names. One keyed on a position would go
  stale on the first reformat and silently re-admit what it recorded.
- **A stale entry is an error.** Fix a violation and `lint:architecture` fails
  until its line is gone. Otherwise the floor never rises and the file stops
  describing anything real.

This repo carries none, and the file does not exist. Keep it that way: a finding
from a new rule is a fix or a decision written beside the rule, not a baseline
entry.

## The plugin arrives built

oxlint loads plugins with a bare `import()`, and `.oxlintrc.json` names the
package's own `@goodbones/oxlint/plugin` export. The published tarball
carries the compiled JavaScript, so no lint command builds anything first and
there is no local `build/` to go stale — a stale one would enforce a stale policy
and still lint green, the same vacuity failure in a different disguise. The
pinned version is what makes that reproducible: bump it deliberately, then run
`pnpm lint:rules` and `pnpm lint:edges`, which is where a behaviour change in the
engine shows up. Every `architecture/*` rule id — `imports`, `exports`,
`members`, `structure`, `surface`, `campaigns` — must be enabled in `.oxlintrc.json`; a family
left out runs in the CLI and not the editor, and the two adapters disagree.

## What the plugin still cannot do

**A Svelte component's markup.** oxlint hands the plugin a `.svelte` file's script
blocks, and the TypeScript pack reads the same blocks for the CLI, so every family
reaches a component's imports, exports and declarations. Neither reads the markup:
an element, an attribute or an expression in the template is ESLint's
(`pnpm lint:svelte`, ADR-0036).

**Anything about the whole graph.** Cycles, orphans and transitive reach need
every file resolved at once, which a per-file rule never has. They live in the
`graph` section and run in `lint:architecture`; oxlint's own `import/no-cycle`
stays enabled beside them for editor-speed feedback on the one of the three it
can approximate, and is probed like everything else.

# The Rust workspace

**Backing ADR:** 0042. The server's policy is three tools over one tree, none of them goodbones,
and nothing in `architecture.yaml` reaches `crates/`.

| Where                                             | What it owns                                                                                                                                                                                                                                                                                                                                                           |
| ------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| the crate graph (rustc, Cargo)                    | a crate names only what it depends on; Cargo refuses cycles — the TS `imports` between tiers and modules, `no-cycles` and every `reach` rule, by construction                                                                                                                                                                                                          |
| `crates/architecture.toml`                        | the manifest `cargo xtask arch` reads: `[[crate]]` kinds (per-kind workspace / external / dev allowlists, `{module}` captured, `only` and `optional` grants), `[[crate_check]]`, `[[crate_feature]]`, `[[folder]]`, `[[requires]]`, `[[naming]]`, `[[surface]]`, `[[members]]`, `[[uses]]`, `[[mod_tree]]`, `[[sql]]` + `[schema_by_module]`, `[[grouped]]`, `[slack]` |
| `deny.toml`                                       | cargo-deny: licences, advisories, sources, and the crate bans with `wrappers` (`tokio-postgres`/`deadpool-postgres` only in `database`, `worker` only in `platform-worker`, axum/reqwest/`<m>-exports` per enumerated module; no openssl / native-tls)                                                                                                                 |
| `clippy.toml`, `[workspace.lints]`                | the panic family denied (`unwrap`, `expect`, `panic!`, indexing, string slicing, printing), admitted in tests; `unsafe_code = "forbid"`                                                                                                                                                                                                                                |
| `xtask/src/probes.rs`, `xtask/fixtures/workspace` | the proof table: every rule's probe, the allowed cases, real-tree edges                                                                                                                                                                                                                                                                                                |

- **`cargo xtask arch`** walks the tree with syn, reads `cargo metadata`, and prints `error[rule]: … --> file:line = help: <message>`. `[[uses]]` rules match every `use` leaf (groups, renames, globs expanded) **and every qualified path** in expressions, types, patterns and parseable macro bodies, `self::`/`super::` made crate-absolute and aliases expanded — a fully qualified path does not walk past them. Limits, accepted: a custom DSL macro, `include!`, `#[path]` and proc-macro output are unseen; a method call on a value of a denied type is not a path. `cargo xtask arch-facts [prefix]` prints what the parser reads per file — write a new `[[uses]]` rule against it, not against memory.
- **Every rule proves itself.** Every rule carries a `probe`; `arch` runs each against its own probe in memory first and stops if one does not refuse it. **`cargo xtask arch-probes`** is `lint:rules` and `lint:edges` together: it plants every probe in a fresh copy of `xtask/fixtures/workspace` and runs the whole pipeline (walk, `cargo metadata`, parse), runs the allowed table, runs cargo-deny's bans with the real `deny.toml`, then copies the real tree, requires it clean (slack included), and runs the real-tree edges. It fails if any rule selects nothing in the fixture (goodbones' "vacant"). Needs cargo-deny; takes a couple of minutes.
- **Slack** is `allowlist-slack`, ceiling 0: a crate-kind grant no crate of that kind uses fails `arch`. A kind whose every crate takes nothing yet counts as vacant, not slack. There is no baseline and no campaign: no carried debt.
- **A new module needs no policy edit** — its crates fall under the `{module}` kinds and folder rules as they appear. A new module _name_ needs one line per ban in `deny.toml` (cargo-deny matches exact names; `unused-wrapper` cannot be silenced, so the gate runs it at `--log-level error`).
- **Widening a grant** is an edit to `crates/architecture.toml`, in review, with the reason written in the kind's `message`. Never relax a rule to make a build green; the module crates' allowlists are deliberately tight, the platform crates' generous.
- `pnpm lint:rust-architecture` = `cargo xtask arch && cargo deny --log-level error check`; `pnpm lint:rust-probes` = `cargo xtask arch-probes`; both run in `pnpm check:rust`, which `pnpm check:all` ends with.
