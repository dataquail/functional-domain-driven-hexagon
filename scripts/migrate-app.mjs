#!/usr/bin/env node
// Runs the Rust migrator (crates/database) over the app schemas, with the repo's .env beneath the
// process environment, as the TypeScript migrator read it: `migrate|reset [--test]`.

import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { readEnv } from "./lib/env-file.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const ENV_PATH = join(ROOT, ".env");

const fromFile = existsSync(ENV_PATH) ? readEnv(ENV_PATH) : {};

const result = spawnSync(
  "cargo",
  [
    "run",
    "--quiet",
    "--locked",
    "-p",
    "database",
    "--bin",
    "migrate",
    "--",
    ...process.argv.slice(2),
  ],
  { cwd: ROOT, env: { ...fromFile, ...process.env }, stdio: "inherit" },
);

if (result.error !== undefined) throw result.error;
process.exit(result.status ?? 1);
