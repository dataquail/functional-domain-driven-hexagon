#!/usr/bin/env node
// The architecture policy's semantics, as edges with expected verdicts.
//
// `lint:rules` proves each RULE ID still fires somewhere; this proves the POLICY
// still says what it is supposed to say — per edge for the import rules, and
// per shape for the graph rules at the bottom. Every row was verified against the
// dependency-cruiser-era config before the manifest replaced it: the `allowed`
// rows are edges that config permitted, the `refused` rows are edges it
// forbade, and the `tightened` rows are edges it permitted that the manifest
// deliberately does not.
//
// A row that changes verdict is either a regression or a decision. Both should
// be visible in a diff.

import * as Result from "effect/Result";
import path from "node:path";
import {
  compileImportRules,
  decodeManifest,
  evaluateGraph,
  evaluateImportEdge,
  findManifestFile,
  lowerManifest,
  readManifestFile,
} from "@goodbones/core";
import { makeModuleResolverFake } from "@goodbones/core/testing";
import { typescriptLanguage } from "@goodbones/typescript";

const repoRoot = process.cwd();

// The same discovery and decode the two hosts run, so the edges are judged
// against the manifest exactly as the plugin and the CLI read it.
const read = await readManifestFile(findManifestFile(repoRoot));
const decoded = decodeManifest(read.configPath, read.manifest, { locate: read.locate });
if (Result.isFailure(decoded)) throw decoded.failure;
const lowered = lowerManifest(decoded.success.manifest, [typescriptLanguage()]);
const compiled = compileImportRules(lowered.imports);
if (Result.isFailure(compiled)) throw compiled.failure;
const rules = compiled.success;

const NPM = (name) => `node_modules/.pnpm/x/node_modules/${name}/index.js`;

// Edges the policy must REFUSE.
const REFUSED = [
  [
    "a View importing a spec file",
    "packages/web/features/orgs/org-picker/org-picker.view.svelte",
    "packages/web/features/orgs/org-picker/org-picker.view-model.test.ts",
  ],
  [
    "a component importing a spec file",
    "packages/components/primitives/button.svelte",
    "packages/components/primitives/button.test.ts",
  ],
  [
    "a View importing effect/Effect",
    "packages/web/features/orgs/org-picker/org-picker.view.svelte",
    "node_modules/.pnpm/effect@4/node_modules/effect/dist/Effect.js",
  ],
  [
    "a ViewModel importing a View",
    "packages/web/features/orgs/org-picker/org-picker.view-model.ts",
    "packages/web/features/orgs/org-picker/org-picker.view.svelte",
  ],
  [
    "a feature importing a route",
    "packages/web/features/orgs/org-picker/org-picker.view.svelte",
    "packages/web/src/routes/(authed)/+layout.svelte",
  ],
  [
    "a cross-feature import",
    "packages/web/features/orgs/org-picker/org-picker.view.svelte",
    "packages/web/features/users/user-list.view-model.ts",
  ],
  [
    "web importing TanStack (refused by the web allowlist)",
    "packages/web/services/atom/api-atoms.shared.ts",
    NPM("@tanstack/svelte-query"),
  ],
  [
    "a pattern importing a feature",
    "packages/components/patterns/app-shell.svelte",
    "packages/web/features/orgs/org-picker/org-picker.view.svelte",
  ],
  [
    "the Model reaching a Svelte UI library",
    "packages/web/services/atom/api-atoms.shared.ts",
    "node_modules/.pnpm/x/node_modules/bits-ui/dist/index.js",
  ],
  [
    "a Svelte pattern reaching a UI library",
    "packages/components/patterns/app-shell.svelte",
    "node_modules/.pnpm/x/node_modules/bits-ui/dist/index.js",
  ],
  [
    "a Svelte component importing web",
    "packages/components/primitives/spinner.svelte",
    "packages/web/services/atom/api-atoms.shared.ts",
  ],
  [
    "a Svelte View reaching the Model past its ViewModel",
    "packages/web/features/users/user-list.view.svelte",
    "packages/web/services/atom/api-atoms.shared.ts",
  ],
  [
    "a Svelte View reaching the registry",
    "packages/web/features/users/user-list.view.svelte",
    "packages/web/services/bridge/registry-context.ts",
  ],
  [
    "a Svelte ViewModel naming the bridge",
    "packages/web/features/users/user-list.view-model.ts",
    "packages/web/services/bridge/atom-bridge.svelte.ts",
  ],
  [
    "a Svelte ViewModel naming Svelte",
    "packages/web/features/users/user-list.view-model.ts",
    NPM("svelte"),
  ],
  [
    "the Svelte app's Model importing a feature",
    "packages/web/services/atom/api-atoms.shared.ts",
    "packages/web/features/users/user-list.view-model.ts",
  ],
  [
    "a Svelte View reaching a UI library past the primitives",
    "packages/web/features/users/user-list.view.svelte",
    "node_modules/.pnpm/x/node_modules/bits-ui/dist/index.js",
  ],
  [
    "the CLI importing @effect/sql-pg",
    "packages/cli/src/main.ts",
    "node_modules/.pnpm/x/node_modules/@effect/sql-pg/dist/index.js",
  ],
  [
    "the CLI importing effect/rpc",
    "packages/cli/src/main.ts",
    "node_modules/.pnpm/effect@4/node_modules/effect/dist/rpc/RpcClient.js",
  ],
  [
    "the web app's Model importing Alchemy",
    "packages/web/services/atom/api-atoms.shared.ts",
    "node_modules/.pnpm/x/node_modules/alchemy/lib/Cloudflare/index.js",
  ],
  [
    "the CLI importing Better Auth",
    "packages/cli/src/main.ts",
    "node_modules/.pnpm/x/node_modules/better-auth/dist/index.mjs",
  ],
  [
    "identity's auth config importing cloudflare:workers outside platform/worker/",
    "packages/identity/src/auth/identity-auth.ts",
    "node_modules/.pnpm/x/node_modules/@cloudflare/workers-types/index.d.ts",
  ],
  ["mcp reaching into the CLI", "packages/mcp/src/main.ts", "packages/cli/src/commands/todos.ts"],
  ["contracts reaching an undeclared package", "packages/contracts/src/Policy.ts", NPM("zod")],
];

// Edges the policy must ALLOW. These matter as much: a rule that refuses
// everything is as broken as one that refuses nothing.
const ALLOWED = [
  [
    "@org/infra declaring the stack with Alchemy (LEGAL)",
    "packages/infra/alchemy.run.ts",
    "node_modules/.pnpm/x/node_modules/alchemy/lib/index.js",
  ],
  [
    "@org/identity configuring Better Auth (LEGAL)",
    "packages/identity/src/auth/identity-auth.ts",
    "node_modules/.pnpm/x/node_modules/better-auth/dist/index.mjs",
  ],
  [
    "api-client using the contracts (LEGAL)",
    "packages/api-client/src/client.ts",
    "packages/contracts/src/CliApi.ts",
  ],
  [
    "the CLI using api-client (LEGAL)",
    "packages/cli/src/main.ts",
    "packages/api-client/src/index.ts",
  ],
  [
    "the identity Worker entrypoint naming the Workers binding types (LEGAL)",
    "packages/identity/src/platform/worker/identity-worker.ts",
    "node_modules/.pnpm/x/node_modules/@cloudflare/workers-types/index.d.ts",
  ],
  [
    "a Svelte primitive using bits-ui (LEGAL)",
    "packages/components/primitives/dialog.svelte",
    "node_modules/.pnpm/x/node_modules/bits-ui/dist/index.js",
  ],
  [
    "a Svelte pattern using a primitive (LEGAL)",
    "packages/components/patterns/app-shell.svelte",
    "packages/components/primitives/stack.svelte",
  ],
  [
    "a Svelte story using its component (LEGAL)",
    "packages/components/primitives/spinner.stories.svelte",
    "packages/components/primitives/spinner.svelte",
  ],
  [
    "a Svelte View reading its ViewModel (LEGAL)",
    "packages/web/features/users/user-list.view.svelte",
    "packages/web/features/users/user-list.view-model.ts",
  ],
  [
    "a Svelte View reading through the bridge (LEGAL)",
    "packages/web/features/users/user-list.view.svelte",
    "packages/web/services/bridge/atom-bridge.svelte.ts",
  ],
  [
    "a Svelte View composing a pattern (LEGAL)",
    "packages/web/features/users/user-list.view.svelte",
    "packages/components/patterns/pagination.svelte",
  ],
  [
    "a Svelte ViewModel reading the Model (LEGAL)",
    "packages/web/features/users/user-list.view-model.ts",
    "packages/web/services/atom/api-atoms.shared.ts",
  ],
  [
    "a route composing a View and the hydration boundary (LEGAL)",
    "packages/web/src/routes/(authed)/users/+page.svelte",
    "packages/web/services/bridge/hydration-boundary.svelte",
  ],
];

// The graph rules, over small synthetic graphs. A per-edge row asks whether one
// import is refused; these ask what a whole shape means — a route through two
// files, a route that steps onto the mediating tier, a file nothing reaches.
// Each row names the rule expected to report, or `null` for a shape the rules
// must stay quiet on; a fourth element lists files that take part in the graph
// with no edge of their own.
const GRAPH = [
  [
    "the contracts package reaching the web app",
    "contracts-reach-nothing",
    [["packages/contracts/src/Policy.ts", "packages/web/services/atom/api-atoms.shared.ts"]],
  ],
  [
    "two CLI files importing each other",
    "no-cycles",
    [
      ["packages/cli/src/commands/auth.ts", "packages/cli/src/internal.ts"],
      ["packages/cli/src/internal.ts", "packages/cli/src/commands/auth.ts"],
    ],
  ],
  [
    "a CLI file nothing imports",
    "no-orphans",
    [["packages/cli/src/main.ts", "packages/cli/src/internal.ts"]],
    ["packages/cli/src/commands/zzorphan.ts"],
  ],
  [
    "the CLI's bin, which nothing imports (LEGAL)",
    null,
    [["packages/cli/src/main.ts", "packages/cli/src/internal.ts"]],
    ["packages/cli/src/main.ts"],
  ],
  [
    "web reaching the contracts package (LEGAL)",
    null,
    [["packages/web/services/atom/api-atoms.shared.ts", "packages/contracts/src/Policy.ts"]],
  ],
];

// The lowered graph rules carry their patterns as regex sources; the evaluator
// takes them compiled.
const regexes = (patterns = []) => patterns.map((source) => new RegExp(source));
const graphRules = {
  cycles: lowered.graph.cycles.map((rule) => ({
    ...rule,
    within: regexes(rule.within),
    withinNot: regexes(rule.withinNot),
  })),
  orphans: lowered.graph.orphans.map((rule) => ({
    ...rule,
    within: regexes(rule.within),
    withinNot: regexes(rule.withinNot),
    entry: regexes(rule.entry),
  })),
  reach: lowered.graph.reach.map((rule) => ({
    ...rule,
    from: regexes(rule.from),
    fromNot: regexes(rule.fromNot),
    to: regexes(rule.to),
    toNot: regexes(rule.toNot),
    via: regexes(rule.via),
  })),
};

const graphOf = (edges, extraFiles = []) => {
  const files = new Set(extraFiles);
  const adjacency = new Map();
  for (const [from, to] of edges) {
    files.add(from);
    files.add(to);
    adjacency.set(from, [...(adjacency.get(from) ?? []), to]);
  }
  return { files: [...files].sort(), edges: adjacency };
};

const refuses = (from, to) => {
  const outcome = evaluateImportEdge(rules, makeModuleResolverFake({ "@probe": to }), {
    importer: from,
    specifier: "@probe",
  });
  return !Result.isFailure(outcome) && outcome.success.length > 0;
};

let wrong = 0;
const check = (label, from, to, expected) => {
  const actual = refuses(from, to);
  const ok = actual === expected;
  if (!ok) wrong += 1;
  process.stdout.write(
    `${ok ? "  " : "!!"} ${expected ? "refuse" : "allow "} ${actual === expected ? "ok " : "GOT " + (actual ? "refuse" : "allow")}  ${label}\n`,
  );
};

for (const [label, from, to] of REFUSED) check(label, from, to, true);
for (const [label, from, to] of ALLOWED) check(label, from, to, false);

let graphWrong = 0;
for (const [label, expected, edges, extraFiles = []] of GRAPH) {
  // The origin of a synthetic route is reached by nothing, so the orphans rule
  // is read only on the files a row lists as taking part without an edge.
  const names = [
    ...new Set(
      evaluateGraph(graphRules, graphOf(edges, extraFiles))
        .filter((v) => v.ruleName !== "no-orphans" || extraFiles.includes(v.file))
        .map((v) => v.ruleName),
    ),
  ];
  const ok = expected === null ? names.length === 0 : names.includes(expected);
  if (!ok) graphWrong += 1;
  process.stdout.write(
    `${ok ? "  " : "!!"} ${expected === null ? "quiet " : "report"} ${ok ? "ok " : `GOT ${names.length === 0 ? "quiet" : names.join(",")}`}  ${label}\n`,
  );
}

const total = REFUSED.length + ALLOWED.length;
process.stdout.write(
  wrong === 0
    ? `\nAll ${total} architecture edges hold (${REFUSED.length} refused, ${ALLOWED.length} allowed).\n`
    : `\n${wrong} of ${total} architecture edges changed verdict.\n`,
);
process.stdout.write(
  graphWrong === 0
    ? `All ${GRAPH.length} graph shapes hold.\n`
    : `${graphWrong} of ${GRAPH.length} graph shapes changed verdict.\n`,
);
process.exitCode = wrong === 0 && graphWrong === 0 ? 0 : 1;
