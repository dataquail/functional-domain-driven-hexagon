#!/usr/bin/env node
// Three tools enforce the rules here: goodbones the architecture policy, oxlint
// the code rules (its JS plugin system is alpha), ESLint the Svelte markup. The
// failure mode that matters is not a crash but a rule going silently vacuous —
// still configured, still "passing", enforcing nothing. A clean run cannot
// distinguish that from a clean codebase.
//
// So each rule gets a probe: a file that violates it, written to the path its
// globs actually match, linted, and asserted on. A rule that stops firing fails
// this script loudly instead of quietly disarming an ADR.

import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";

const repoRoot = process.cwd();

// Probe filenames must not start with an underscore. The folder-structure
// plugin mangles a leading `_` when substituting `{node-name}`, so an
// `enforceExistence` rule fires on such a file whether or not its sibling
// exists — a parity probe named that way passes vacuously, which is the exact
// failure mode this script exists to catch.
/** @type {Array<{rule: string, file: string, source: string, message?: string, linter?: "eslint" | "goodbones"}>} */
const PROBES = [
  {
    linter: "goodbones",
    rule: "server-src/modules/{module}/layout",
    file: "packages/server/src/modules/todos/zzprobe-stray.ts",
    source: "export const probe = 1;\n",
  },
  {
    // Naming: the stereotype suffix is right, the concept name in front of it
    // is not. Without this the layout rule admits the file and nothing else
    // looks at the name.
    linter: "goodbones",
    rule: "server-src/modules/{module}/commands/naming",
    file: "packages/server/src/modules/todos/commands/zzProbeStray.handler.ts",
    source: "export const probe = 1;\n",
  },
  {
    // Named after its folder: the right shape, the wrong aggregate.
    linter: "goodbones",
    rule: "server-src/modules/{module}/domain/{subdomain}/*.root.ts/naming",
    file: "packages/server/src/modules/todos/domain/todo/zzprobe-stray.root.ts",
    source: "export const probe = 1;\n",
  },
  {
    linter: "goodbones",
    rule: "bus-factories-at-composition-roots",
    file: "packages/server/src/modules/todos/commands/zzprobe-bus.handler.ts",
    source:
      'import { makeCommandBus } from "@effect-server-utils/cqrs";\n\nexport const probe = makeCommandBus;\n',
  },
  {
    // The surface family: what a file may export. A default export where the
    // manifest admits none, and a star re-export where it admits none.
    linter: "goodbones",
    rule: "server-src/surface-0",
    file: "packages/server/src/zzprobe-default.ts",
    source: "const probe = 1;\nexport default probe;\n",
  },
  {
    linter: "goodbones",
    rule: "server-src/surface-1",
    file: "packages/server/src/modules/todos/commands/zzprobe-star.command.ts",
    source: 'export * from "@/modules/todos/commands/create-todo.command.js";\n',
  },
  {
    // A handler file with two handlers in it — the count demand, which is a
    // statement about the file's whole surface rather than any one site.
    linter: "goodbones",
    rule: "server-src/modules/{module}/commands/*.handler.ts/surface-0",
    file: "packages/server/src/modules/todos/commands/zzprobe-two.handler.ts",
    source: "export const zzProbeOneHandler = 1;\nexport const zzProbeTwoHandler = 2;\n",
  },
  {
    rule: "local/no-array-push-spread",
    file: "packages/server/src/zzprobe-push.ts",
    source:
      "const items: Array<number> = [];\nconst target: Array<number> = [];\ntarget.push(...items);\n\nexport const probe = target;\n",
  },
  {
    linter: "goodbones",
    rule: "no-effect-namespace-imports",
    file: "packages/server/src/zzprobe-effect-ns.ts",
    source: 'import { Effect } from "effect";\n\nexport const probe = Effect;\n',
  },
  {
    // A namespace binding of a fenced library: goodbones sees `import *
    // as`, `export *`, `import()` and `require()` as the one `*` binding.
    linter: "goodbones",
    rule: "no-whole-server-utils-imports",
    file: "packages/server/src/modules/todos/commands/zzprobe-ns.handler.ts",
    source: 'import * as Cqrs from "@effect-server-utils/cqrs";\n\nexport const probe = Cqrs;\n',
  },
  {
    // The effecttsgo rules exist only while `effect-tsgo patch --oxlint` is
    // applied to the oxlint binary, and that patch is reapplied by `prepare` on
    // every install. This probe is what catches a reinstall that silently
    // dropped it.
    rule: "effecttsgo/floating-effect",
    file: "packages/server/src/zzprobe-floating-effect.ts",
    source:
      'import * as Effect from "effect/Effect";\n\n' +
      "export const probe = (): void => {\n" +
      '  Effect.log("dropped");\n' +
      "};\n",
  },
  {
    // The jsPlugins load by path or package; a plugin that fails to load takes
    // every rule it ships with it, so one probe per plugin.
    rule: "effect/noTernary",
    file: "packages/server/src/zzprobe-no-ternary.ts",
    source: "export const probe = (flag: boolean): number => (flag ? 1 : 2);\n",
  },
  {
    rule: "effect-oxc/no-js-extension-imports",
    file: "packages/server/src/zzprobe-js-extension.ts",
    source: 'export { probe } from "./zzprobe-target.js";\n',
  },
  {
    rule: "anti-slop/no-reflect-get",
    file: "packages/server/src/zzprobe-reflect-get.ts",
    source:
      'export const probe = (owner: { readonly a: number }): number => Reflect.get(owner, "a");\n',
  },
  {
    rule: "anti-slop-effect/no-manual-tag-comparison",
    file: "packages/server/src/zzprobe-manual-tag.ts",
    source:
      'export const probe = (value: { readonly _tag: "A" | "B" }): boolean => value._tag === "A";\n',
  },
  {
    // A real violation in the shape production code actually takes: a bare `sql`
    // tag reading another module's schema, with the quotes ADR-0020 requires on
    // a reserved word. The rule this replaced could see neither.
    rule: "local/no-cross-schema-sql-access",
    file: "packages/server/src/modules/todos/queries/zzprobe-cross-schema.handler.ts",
    source:
      'import { Database } from "@org/database/index";\n' +
      'import * as Effect from "effect/Effect";\n\n' +
      "export const probe = Effect.flatMap(\n" +
      "  Database.Database,\n" +
      '  (sql) => sql`SELECT id FROM "user".users`,\n' +
      ");\n",
  },
  {
    // The other half of the rule: a table with no schema at all.
    rule: "local/no-cross-schema-sql-access",
    file: "packages/server/src/modules/todos/queries/zzprobe-unqualified.handler.ts",
    source:
      'import { Database } from "@org/database/index";\n' +
      'import * as Effect from "effect/Effect";\n\n' +
      "export const probe = Effect.flatMap(\n" +
      "  Database.Database,\n" +
      "  (sql) => sql`SELECT id FROM todos`,\n" +
      ");\n",
  },
  {
    // The alias root differs per package (server: src/, web: package root), so
    // each aliased package is probed separately — a package missing from the
    // rule's map makes it silently vacuous there, which is how web went
    // unenforced while being configured for it.
    rule: "local/no-deep-relative-imports",
    file: "packages/server/src/zzprobe/deep/probe.ts",
    source:
      'import { probe as p } from "../../globals/application/ddd/ids";\n\nexport const probe = p;\n',
  },
  {
    rule: "local/no-deep-relative-imports",
    file: "packages/web/features/zzprobe/deep/probe.view-model.ts",
    source:
      'import { probe as p } from "../../../services/format/probe";\n\nexport const probe = p;\n',
  },
  {
    rule: "local/no-relative-import-outside-package",
    file: "packages/server/src/zzprobe-outside-pkg.ts",
    source:
      'import { probe as p } from "../../contracts/src/index.js";\n\nexport const probe = p;\n',
  },
  {
    linter: "goodbones",
    rule: "server-src/modules/{module}/domain/{subdomain}/*.repository.ts/members-0",
    file: "packages/server/src/modules/todos/domain/todo/zzprobe-dumb.repository.ts",
    source:
      "export type ProbeRepositoryShape = {\n  readonly findOneById: (id: string) => string;\n};\n",
  },
  {
    // goodbones reads a Svelte component's script blocks; these two prove both
    // families reach a `.svelte` file: a component without its story,
    // and one that imports the web app.
    linter: "goodbones",
    rule: "components/primitives/*.svelte/requires",
    message: "needs a sibling *.stories.svelte",
    file: "packages/components/primitives/zzprobe-parity.svelte",
    source: '<script lang="ts">\n  const probe = 1;\n</script>\n\n<span>{probe}</span>\n',
  },
  {
    linter: "goodbones",
    rule: "components/primitives/imports",
    file: "packages/components/primitives/zzprobe-web.svelte",
    source:
      '<script lang="ts">\n  import { probe } from "../../web/test/setup";\n</script>\n\n<span>{probe}</span>\n',
  },
  {
    // The parity half of the taxonomy (21 enforceExistence rules) was entirely
    // unprobed — only layout was. These three cover its distinct mechanisms:
    // the cross-folder port trio, a same-folder {node-name}.test.ts, and the
    // {node-name}.integration.test.ts variant.
    linter: "goodbones",
    rule: "server-src/modules/{module}/domain/{subdomain}/*.repository.ts/requires",
    file: "packages/server/src/modules/todos/domain/todo/zzprobe-parity.repository.ts",
    source:
      "export type ProbeRepositoryShape = {\n  readonly findOne: (spec: unknown) => unknown;\n};\n",
  },
  {
    linter: "goodbones",
    rule: "server-src/modules/{module}/commands/*.handler.ts/requires",
    file: "packages/server/src/modules/todos/commands/zzprobe-parity.handler.ts",
    source: "export const probeParityHandler = () => null;\n",
  },
  {
    linter: "goodbones",
    rule: "server-src/modules/{module}/interface/http/*.endpoint.ts/requires",
    file: "packages/server/src/modules/todos/interface/http/zzprobe-parity.endpoint.ts",
    source: "export const probeParityEndpoint = () => null;\n",
  },
  {
    linter: "goodbones",
    rule: "web/features/{feature}/*.view-model.ts/requires",
    file: "packages/web/features/zzprobe/parity.view-model.ts",
    source: "export const probeAtom = null;\n",
  },
  {
    // Every rule of the manifest already carries a `probe` goodbones refuses to
    // load without. What these prove is the WIRING: that the check walks this
    // tree, its globs match real paths, and resolution is live rather than
    // quietly failing open.
    linter: "goodbones",
    rule: "server-src/modules/{module}/commands/imports",
    file: "packages/server/src/modules/todos/commands/zzprobe-arch.handler.ts",
    source:
      'import { OrganizationRepository } from "@/modules/organization/domain/organization/organization.repository.js";\n\nexport const probe = OrganizationRepository;\n',
  },
  {
    // An import nobody can resolve is an import no rule can police, so the
    // resolver failing open would disarm every rule at once without changing a
    // single line of config.
    linter: "goodbones",
    rule: "unresolved-import",
    file: "packages/server/src/zzprobe-unresolved.ts",
    source: 'import { probe } from "@org/definitely-not-a-real-package";\n\nexport { probe };\n',
  },
  {
    // No rule sees what is in a file that does not parse, so the check has to name it.
    linter: "goodbones",
    rule: "unparsed-file",
    file: "packages/server/src/zzprobe-unparsed.ts",
    source: "export const probe = (: number => {;\n",
  },
  {
    // A repo-wide deny is named by its position, so these are matched on their
    // message too: a deny added above one must not leave another answering for it.
    // Alchemy is
    // installed only under @org/infra, so the probe reaches it by path — the
    // rule matches the resolved file, whatever the specifier.
    linter: "goodbones",
    rule: "repo/deny-3",
    message: "Alchemy is infrastructure-as-code and stays in @org/infra.",
    file: "packages/server/src/zzprobe-alchemy.ts",
    source:
      'import * as Alchemy from "../../infra/node_modules/alchemy/lib/index.js";\n\nexport const probe = Alchemy;\n',
  },
  {
    linter: "goodbones",
    rule: "repo/deny-5",
    message: "Better Auth is the identity provider's implementation and stays in @org/identity.",
    file: "packages/server/src/zzprobe-better-auth.ts",
    source:
      'import { betterAuth } from "../../identity/node_modules/better-auth/dist/index.mjs";\n\nexport const probe = betterAuth;\n',
  },
  {
    linter: "goodbones",
    rule: "repo/deny-10",
    message:
      "Only a Worker entrypoint, in a platform/worker/ folder, may import cloudflare:workers",
    file: "packages/server/src/zzprobe-workers.ts",
    source: 'import { env } from "cloudflare:workers";\n\nexport const probe = env;\n',
  },
  {
    linter: "goodbones",
    rule: "repo/deny-7",
    message:
      "Only the Svelte component library's primitives/ may name a third-party visual library.",
    file: "packages/components/providers/zzprobe-bits.svelte",
    source:
      '<script lang="ts">\n  import { Label } from "bits-ui";\n</script>\n\n<Label.Root>probe</Label.Root>\n',
  },
  {
    // The prop surface, read out of a Svelte component's module script.
    linter: "goodbones",
    rule: "components/members-0",
    message: "reopens the component's surface to arbitrary paint",
    file: "packages/components/patterns/zzprobe-members.svelte",
    source:
      '<script module lang="ts">\n  export type ZzProbeProps = { readonly class?: string };\n</script>\n\n<span>probe</span>\n',
  },
  {
    // oxlint cannot see a Svelte template, so these run through ESLint
    // (ADR-0036): a pattern painting a raw element, a class, and a style.
    linter: "eslint",
    rule: "svelte/no-restricted-html-elements",
    file: "packages/components/patterns/zzprobe-element.svelte",
    source: "<div>probe</div>\n",
  },
  {
    linter: "eslint",
    rule: "no-restricted-syntax",
    message: "A class or a style handed to an element from a screen",
    file: "packages/components/patterns/zzprobe-class.svelte",
    source:
      '<script lang="ts">\n  import Stack from "../primitives/stack.svelte";\n</script>\n\n<Stack class="p-4" />\n',
  },
  {
    linter: "eslint",
    rule: "svelte/no-inline-styles",
    file: "packages/components/patterns/zzprobe-style.svelte",
    source: '<span style="color: red">probe</span>\n',
  },
  {
    // The SvelteKit app's MVVM (ADR-0037), read out of script blocks: a View
    // holding state, a View reaching past its ViewModel, a ViewModel running an
    // Effect by hand, and a file in features/ with no view-tier stereotype.
    linter: "goodbones",
    rule: "web/features/{feature}/*.view.svelte/members-0",
    message: "puts state or behaviour in the View",
    file: "packages/web/features/zzprobe/probe.view.svelte",
    source: '<script lang="ts">\n  let count = $state(0);\n</script>\n\n{count}\n',
  },
  {
    linter: "goodbones",
    rule: "web/features/{feature}/*.view.svelte/imports",
    message: "A View depends on its ViewModel and the bridge that reads it",
    file: "packages/web/features/zzprobe/reach.view.svelte",
    source:
      '<script lang="ts">\n  import { apiTransportAtom } from "@/services/atom/api-transport.shared";\n  const probe = apiTransportAtom;\n</script>\n\n{String(probe)}\n',
  },
  {
    // A `>` inside an attribute must not end the script tag, or the imports go unread.
    linter: "goodbones",
    rule: "web/features/{feature}/*.view.svelte/imports",
    file: "packages/web/features/zzprobe/generic.view.svelte",
    source:
      '<script lang="ts" generics="T extends Record<string, unknown>">\n  import { apiTransportAtom } from "@/services/atom/api-transport.shared";\n  const { row }: { readonly row: T } = $props();\n</script>\n\n{String(row)}{String(apiTransportAtom)}\n',
  },
  {
    linter: "goodbones",
    rule: "web/features/{feature}/*.view-model.ts/members-0",
    message: "runs an Effect by hand, outside the atom runtime",
    file: "packages/web/features/zzprobe/probe.view-model.ts",
    source:
      'import * as Effect from "effect/Effect";\n\nexport const probe = Effect.runPromise(Effect.void);\n',
  },
  {
    linter: "goodbones",
    rule: "web/features/layout",
    file: "packages/web/features/zzprobe-untiered.ts",
    source: "export const probe = 1;\n",
  },
  {
    // The same markup rules as the library's patterns, on the app's Views and routes.
    linter: "eslint",
    rule: "svelte/no-restricted-html-elements",
    file: "packages/web/features/zzprobe/element.view.svelte",
    source: "<div>probe</div>\n",
  },
  {
    linter: "eslint",
    rule: "no-restricted-syntax",
    message: "A class or a style handed to an element from a screen",
    file: "packages/web/src/routes/zzprobe/+page.svelte",
    source:
      '<script lang="ts">\n  import Stack from "@org/components/primitives/stack.svelte";\n</script>\n\n<Stack class="p-4" />\n',
  },
  {
    // Circularity is the one dependency-cruiser rule with no per-file
    // equivalent; oxlint's own rule replaced it, so it needs the same proof.
    rule: "import/no-cycle",
    file: "packages/server/src/zzprobe-cycle-a.ts",
    source: 'import { b } from "./zzprobe-cycle-b.js";\n\nexport const a = () => b;\n',
  },
  {
    rule: "import/no-cycle",
    file: "packages/server/src/zzprobe-cycle-b.ts",
    source: 'import { a } from "./zzprobe-cycle-a.js";\n\nexport const b = () => a;\n',
  },
];

// Every folder of a probe path that did not already exist.
const foldersOf = (file) => {
  const folders = [];
  const segments = path.dirname(file).split("/");
  for (let depth = segments.length; depth > 0; depth -= 1) {
    const folder = segments.slice(0, depth).join("/");
    if (existsSync(path.join(repoRoot, folder))) break;
    folders.push(folder);
  }
  return folders;
};

const written = [];
// Folders the probes created. Removed after the files, deepest first — an empty
// stray folder is invisible to git and to the taxonomy rule, so left behind it
// accumulates silently.
const createdFolders = new Set();
const cleanup = () => {
  for (const file of written.toReversed()) {
    rmSync(path.join(repoRoot, file), { force: true });
  }
  for (const folder of [...createdFolders].sort((a, b) => b.length - a.length)) {
    // Recursive is safe and deliberate: these are folders that did not exist
    // before this run, so everything in them is the run's own.
    rmSync(path.join(repoRoot, folder), { force: true, recursive: true });
  }
};

process.on("exit", cleanup);
process.on("SIGINT", () => process.exit(130));

for (const probe of PROBES) {
  const absolute = path.join(repoRoot, probe.file);
  for (const folder of foldersOf(probe.file)) createdFolders.add(folder);
  mkdirSync(path.dirname(absolute), { recursive: true });
  writeFileSync(absolute, probe.source);
  written.push(probe.file);
}

const oxlintProbes = PROBES.filter((probe) => probe.linter === undefined);
const eslintProbes = PROBES.filter((probe) => probe.linter === "eslint");

let output = "";
try {
  output = execFileSync("npx", ["oxlint", "--format=json", ...oxlintProbes.map((p) => p.file)], {
    cwd: repoRoot,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
} catch (error) {
  // oxlint exits non-zero because the probes are violations. That is the point.
  output = typeof error.stdout === "string" ? error.stdout : "";
}

const diagnostics = (JSON.parse(output || '{"diagnostics":[]}').diagnostics ?? []).map((d) => ({
  rule: (d.code ?? "").replace(/^(.+?)\((.+)\)$/, "$1/$2"),
  file: (d.filename ?? d.labels?.[0]?.filename ?? "").replace(/^\.\//, ""),
  message: d.message ?? "",
}));

let eslintOutput = "";
try {
  eslintOutput = execFileSync(
    "npx",
    ["eslint", "--format=json", ...eslintProbes.map((p) => p.file)],
    {
      cwd: repoRoot,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    },
  );
} catch (error) {
  eslintOutput = typeof error.stdout === "string" ? error.stdout : "";
}

for (const result of JSON.parse(eslintOutput || "[]")) {
  for (const message of result.messages) {
    diagnostics.push({
      rule: message.ruleId ?? "",
      file: path.relative(repoRoot, result.filePath),
      message: message.message,
    });
  }
}

// The gate itself, over the roots the gate walks. Not `npx`: goodbones is not an
// npm package, so a missing binary would send npx to the registry for the name.
const checked = spawnSync("node_modules/.bin/goodbones", ["check", "packages", "--json"], {
  cwd: repoRoot,
  encoding: "utf8",
  maxBuffer: 64 * 1024 * 1024,
});
if (!checked.stdout) {
  throw new Error(
    `goodbones check did not run: ${checked.error?.message ?? checked.stderr.trim()}\n` +
      "Run `pnpm install` without SKIP_GOODBONES.",
  );
}
const report = JSON.parse(checked.stdout);
for (const { file, message, ruleName } of report.violations) {
  diagnostics.push({ rule: ruleName, file, message });
}
for (const { detail, file } of report.unresolved) {
  diagnostics.push({ rule: "unresolved-import", file, message: detail });
}
for (const file of report.unparsed) {
  diagnostics.push({ rule: "unparsed-file", file, message: "" });
}

const results = PROBES.map((probe) => ({
  rule: probe.rule,
  fired: diagnostics.some(
    (d) =>
      d.rule === probe.rule &&
      d.file === probe.file &&
      (probe.message === undefined || d.message.includes(probe.message)),
  ),
}));

const width = Math.max(...results.map((r) => r.rule.length));
for (const { fired, rule } of results) {
  process.stdout.write(
    `  ${fired ? "✓" : "✗"}  ${rule.padEnd(width)}  ${fired ? "fires" : "SILENT — rule is vacuous"}\n`,
  );
}

const silent = results.filter((r) => !r.fired);
if (silent.length > 0) {
  process.stderr.write(
    `\n${silent.length} of ${results.length} architectural rules did not fire on a known violation.\n` +
      "A configured rule that reports nothing enforces nothing. Fix the rule or its config.\n",
  );
  process.exitCode = 1;
} else {
  process.stdout.write(`\nAll ${results.length} architectural rules fire on a known violation.\n`);
}
