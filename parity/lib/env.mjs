// Paths, the fixture and the child environment shared by the parity rig's upstream stack
// (upstream.mjs) and its seeding (seed.mjs). The upstream home is a fresh temp dir, never ~/.t3;
// the child env is an allow-list (no inherited T3CODE_* / VITE_* variables).
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
export const ROOT = path.resolve(here, "../..");
export const UPSTREAM = process.env.T3_UPSTREAM ?? "/home/bolt/git/refs/t3code-upstream";
export const STATE = path.join(os.tmpdir(), `rt3c-parity-${os.userInfo().uid}`);
export const HOME = path.join(STATE, "home");

export const fixture = JSON.parse(fs.readFileSync(path.join(ROOT, "parity/fixture.json"), "utf8"));

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export function childEnv(extra = {}) {
  const keep = ["PATH", "USER", "LOGNAME", "LANG", "LC_ALL", "TERM", "SHELL", "TMPDIR", "VP_HOME"];
  const env = {};
  for (const k of keep) if (process.env[k] !== undefined) env[k] = process.env[k];
  // A HOME of our own, so nothing resolves `~/.t3` to the live install.
  env.HOME = path.join(STATE, "user-home");
  env.PATH = `${path.join(HOME, "bin")}:${env.PATH ?? ""}`;
  env.T3CODE_AUTO_BOOTSTRAP_PROJECT_FROM_CWD = "0";
  env.T3CODE_DEV_SEED = "0";
  env.T3CODE_TELEMETRY_ENABLED = "false";
  env.T3CODE_ENVIRONMENT_LABEL = fixture.environment.label;
  env.T3CODE_ENVIRONMENT_MACHINE_KIND = fixture.environment.machine;
  return { ...env, ...extra };
}

/** Runs upstream's `t3` CLI against the parity home: `{ status, stdout, stderr }`. */
export function t3(args) {
  try {
    const stdout = execFileSync(process.execPath, ["apps/server/src/bin.ts", ...args, "--base-dir", HOME], {
      cwd: UPSTREAM,
      env: childEnv(),
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      timeout: 120_000,
    });
    return { status: 0, stdout, stderr: "" };
  } catch (e) {
    if (typeof e.status !== "number") throw e;
    return { status: e.status, stdout: e.stdout ?? "", stderr: e.stderr ?? "" };
  }
}

/** `t3`, failing unless it exits 0. */
export function cli(args) {
  const r = t3(args);
  if (r.status !== 0) throw new Error(`t3 ${args.join(" ")} failed (${r.status}): ${r.stderr || r.stdout}`);
  return r.stdout;
}
