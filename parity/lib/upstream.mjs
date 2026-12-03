// An isolated upstream T3 Code dev stack (server + Vite) for captures, seeded from
// parity/fixture.json. Safety: its state lives in a fresh temp dir, never ~/.t3; the child env
// is an allow-list (no inherited T3CODE_* / VITE_* variables); only process groups this module
// started are ever signalled.
import { spawn, execFileSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
export const ROOT = path.resolve(here, "../..");
export const UPSTREAM = process.env.T3_UPSTREAM ?? "/home/bolt/git/refs/t3code-upstream";
export const STATE = path.join(os.tmpdir(), `rt3c-parity-${os.userInfo().uid}`);
const HOME = path.join(STATE, "home");
const STACK = path.join(STATE, "stack.json");
const BASE_WEB_PORT = 5733; // mirror of dev-runner.ts
// The replay agent stands in for every model; real providers are off so nothing paid runs.
// Mirror of REAL_PROVIDERS in upstream scripts/scenarios/start-app.ts.
const REAL_PROVIDERS = ["codex", "claudeAgent", "cursor", "muse", "pi", "opencode", "antigravity"];

export const fixture = JSON.parse(fs.readFileSync(path.join(ROOT, "parity/fixture.json"), "utf8"));
// Bump when seeding or `rewrite` changes what a seeded home holds.
const SEED_VERSION = 2;
const seedHash = createHash("sha256")
  .update(JSON.stringify({ SEED_VERSION, fixture }))
  .digest("hex")
  .slice(0, 12);

function assertIsolated(dir) {
  const live = path.join(os.homedir(), ".t3");
  const rel = path.relative(live, path.resolve(dir));
  if (!rel.startsWith("..") && !path.isAbsolute(rel)) {
    throw new Error(`refusing to use ${dir}: it is inside ${live}`);
  }
}

function childEnv(extra = {}) {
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

/** Whether `pid` is still the dev runner this module started (a reused pid is someone else's). */
const alive = (pid) => {
  try {
    return fs.readFileSync(`/proc/${pid}/cmdline`, "utf8").includes("scripts/dev-runner.ts");
  } catch {
    try {
      process.kill(pid, 0);
      return process.platform !== "linux";
    } catch {
      return false;
    }
  }
};

const freePort = (port = 0, host = "127.0.0.1") =>
  new Promise((resolve) => {
    const srv = net.createServer();
    srv.once("error", () => resolve(null));
    srv.listen(port, host, () => {
      const { port: got } = srv.address();
      srv.close(() => resolve(got));
    });
  });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function waitFor(what, fn, timeoutMs, pids) {
  const end = Date.now() + timeoutMs;
  for (;;) {
    try {
      const v = await fn();
      if (v) return v;
    } catch {}
    if (pids?.some((p) => !alive(p))) throw new Error(`${what}: a dev process exited (see ${STATE}/*.log)`);
    if (Date.now() > end) throw new Error(`${what}: timed out (see ${STATE}/*.log)`);
    await sleep(300);
  }
}

function cli(args, { allowExit = [0] } = {}) {
  try {
    return execFileSync(process.execPath, ["apps/server/src/bin.ts", ...args, "--base-dir", HOME], {
      cwd: UPSTREAM,
      env: childEnv(),
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      timeout: 120_000,
    });
  } catch (e) {
    if (allowExit.includes(e.status)) return e.stdout;
    throw new Error(`t3 ${args.join(" ")} failed (${e.status}): ${e.stderr || e.message}`);
  }
}

function readStack() {
  try {
    return JSON.parse(fs.readFileSync(STACK, "utf8"));
  } catch {
    return null;
  }
}

/** A stack from an earlier `--keep` run, if it is still up and seeded from this fixture. */
async function reusable() {
  const s = readStack();
  if (!s || s.seedHash !== seedHash || !s.pids.every(alive)) return null;
  const ok = await fetch(`${s.origin}/.well-known/t3/environment`).then((r) => r.ok, () => false);
  return ok ? s : null;
}

function prepareHome() {
  assertIsolated(STATE);
  fs.rmSync(HOME, { recursive: true, force: true });
  fs.mkdirSync(path.join(HOME, "userdata"), { recursive: true });
  fs.mkdirSync(path.join(HOME, "bin"), { recursive: true });
  fs.mkdirSync(path.join(STATE, "user-home"), { recursive: true });
  const noModel = path.join(HOME, "bin", "no-model");
  fs.writeFileSync(noModel, '#!/bin/sh\necho "parity runs no model" >&2\nexit 1\n', { mode: 0o755 });
  fs.writeFileSync(
    path.join(HOME, "userdata/settings.json"),
    JSON.stringify({
      defaultModelSelection: { instanceId: "devReplay", model: "showcase" },
      // The server settles threads idle for 7 days by its own clock, which runs a year or more
      // past the fixture's `now`: left on, every seeded thread lands in the collapsed Settled
      // shelf. Under the fixture's clock none is that old, so no thread would settle anyway;
      // `section` in fixture.json settles the ones that should be.
      sidebarAutoSettleAfterDays: null,
      providerInstances: Object.fromEntries(
        REAL_PROVIDERS.map((driver) => [
          driver,
          { driver, enabled: false, ...(driver === "codex" ? { config: { binaryPath: noModel } } : {}) },
        ]),
      ),
    }),
  );
}

async function launch() {
  const serverPort = await freePort();
  let webPort = 5800;
  while (!(await freePort(webPort))) webPort++;
  const origin = `http://127.0.0.1:${webPort}`;
  const credential = randomBytes(32).toString("hex");
  const runner = (mode, extra) => [
    "scripts/dev-runner.ts",
    mode,
    "--home-dir",
    HOME,
    "--no-seed",
    "--port",
    String(serverPort),
    "--dev-url",
    origin,
    ...extra,
  ];
  const env = childEnv({ T3CODE_PORT_OFFSET: String(webPort - BASE_WEB_PORT) });
  const start = (name, args, extraEnv) => {
    const log = fs.openSync(path.join(STATE, `${name}.log`), "w");
    const child = spawn(process.execPath, args, {
      cwd: UPSTREAM,
      env: { ...env, ...extraEnv },
      detached: true, // its own process group, so stop() reaches Vite and the server under it
      stdio: ["ignore", log, log],
    });
    child.unref();
    return child.pid;
  };
  const server = start("server", runner("dev:server", []), {
    T3CODE_DEV_ALLOWED_ORIGINS: origin,
    T3CODE_DEV_AUTH_TOKEN: credential,
  });
  const web = start("web", runner("dev:web", ["--", "--host", "127.0.0.1"]), {});
  const stack = { pids: [server, web], origin, credential, seedHash: null, threads: {} };
  fs.writeFileSync(STACK, JSON.stringify(stack, null, 2), { mode: 0o600 });
  // Stop what this started if the caller is interrupted before it can.
  const onSignal = () => {
    stop(stack);
    process.exit(130);
  };
  process.once("SIGINT", onSignal).once("SIGTERM", onSignal);
  try {
    await waitUntilUp(stack, origin);
  } catch (e) {
    stop(stack);
    throw e;
  }
  return stack;
}

async function waitUntilUp(stack, origin) {
  await waitFor(
    "server",
    () => fs.existsSync(path.join(HOME, "userdata/server-runtime.json")),
    180_000,
    stack.pids,
  );
  await waitFor(
    "web",
    () => fetch(`${origin}/.well-known/t3/environment`).then((r) => r.ok),
    180_000,
    stack.pids,
  );
  stack.environmentId = (await (await fetch(`${origin}/.well-known/t3/environment`)).json()).environmentId;
}

function seed(stack) {
  const workspaces = {};
  for (const p of fixture.projects) {
    const dir = path.join(HOME, "workspaces", p.name);
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, "README.md"), `# ${p.name}\n`);
    const git = (...a) => execFileSync("git", a, { cwd: dir, stdio: "ignore", env: childEnv() });
    git("init", "--quiet", "--initial-branch=main");
    git("add", "--all");
    git("-c", "user.name=Parity", "-c", "user.email=parity@example.invalid", "commit", "--quiet", "-m", "Initial commit");
    cli(["project", "add", dir, "--title", p.name]);
    workspaces[p.id] = dir;
  }
  // Oldest first, so the server's own ordering matches the fixture's before timestamps are set.
  const threads = [...fixture.threads].sort((a, b) => b.minsAgo - a.minsAgo);
  for (const t of threads) {
    const out = cli(
      [
        "thread", "start", workspaces[t.project], t.message ?? t.title,
        "--title", t.title, "--provider", "devReplay", "--model", t.replay ?? "multi-turn",
        "--wait", "--json",
      ],
      { allowExit: [0, 1, 2] },
    );
    stack.threads[t.id] = JSON.parse(out.trim().split("\n").pop()).threadId;
  }
}

const REPLIED = "first fixture turn complete"; // what the multi-turn replay answers first
const ISO = /\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z/g;

/**
 * With the server stopped: moves each seeded thread's timestamps so its last activity is
 * `minsAgo` before the fixture's `now`, and swaps replayed text for the fixture's. These are
 * projection rows only (what clients read); the event log is left alone, as upstream's
 * sqlite-fixtures guide says to for visual fixtures.
 */
async function rewrite(stack) {
  const { DatabaseSync } = await import("node:sqlite");
  const db = new DatabaseSync(path.join(HOME, "userdata/statev2.sqlite"));
  const now = Date.parse(fixture.now);
  const tables = db
    .prepare("SELECT name FROM sqlite_schema WHERE type='table' AND name LIKE 'orchestration_v2_projection_%'")
    .all()
    .map((r) => r.name)
    .filter((t) => db.prepare(`PRAGMA table_info(${t})`).all().some((c) => c.name === "thread_id"));
  db.exec("BEGIN");
  for (const t of fixture.threads) {
    const id = stack.threads[t.id];
    const row = db.prepare("SELECT updated_at FROM orchestration_v2_projection_threads WHERE thread_id = ?").get(id);
    const delta = now - t.minsAgo * 60_000 - Date.parse(row.updated_at);
    const shift = (v) =>
      typeof v !== "string"
        ? v
        : v.replace(ISO, (iso) => new Date(Date.parse(iso) + delta).toISOString())
            .replaceAll(REPLIED, t.reply ?? REPLIED);
    for (const table of tables) {
      const info = db.prepare(`PRAGMA table_info(${table})`).all();
      const cols = info.map((c) => c.name);
      // Some tables are WITHOUT ROWID: rows are found by their primary key (as it was read).
      const key = info.filter((c) => c.pk > 0).map((c) => c.name);
      const where = key.length ? key.map((k) => `${k} IS ?`).join(" AND ") : "rowid = ?";
      const rows = db.prepare(`SELECT ${key.length ? "" : "rowid AS _r, "}* FROM ${table} WHERE thread_id = ?`).all(id);
      for (const r of rows) {
        const changed = cols.filter((c) => shift(r[c]) !== r[c]);
        if (!changed.length) continue;
        db.prepare(`UPDATE ${table} SET ${changed.map((c) => `${c} = ?`).join(", ")} WHERE ${where}`)
          .run(...changed.map((c) => shift(r[c])), ...(key.length ? key.map((k) => r[k]) : [r._r]));
      }
    }
  }
  // Sidebar sections (fixture `section`), written after the shift so it leaves them alone.
  const INDEFINITE = "9999-12-31T23:59:59.000Z"; // upstream INDEFINITE_SNOOZE_UNTIL
  for (const t of fixture.threads.filter((t) => t.section)) {
    const id = stack.threads[t.id];
    const row = db.prepare("SELECT payload_json FROM orchestration_v2_projection_threads WHERE thread_id = ?").get(id);
    const payload = JSON.parse(row.payload_json);
    const at = new Date(now - t.minsAgo * 60_000).toISOString();
    if (t.section === "pinned") Object.assign(payload, { pinnedAt: at, pinOrderKey: null });
    else if (t.section === "snoozed") Object.assign(payload, { snoozedUntil: INDEFINITE, snoozedAt: at });
    else if (t.section === "settled") Object.assign(payload, { settledOverride: "settled", settledAt: at });
    else throw new Error(`${t.id}: unknown section "${t.section}"`);
    db.prepare("UPDATE orchestration_v2_projection_threads SET payload_json = ? WHERE thread_id = ?")
      .run(JSON.stringify(payload), id);
  }
  const projectTime = new Date(now - 30 * 24 * 3600_000).toISOString();
  db.prepare("UPDATE projection_projects SET created_at = ?, updated_at = ?").run(projectTime, projectTime);
  db.exec("COMMIT");
  db.close();
}

/**
 * A seeded stack and whether this call started it. Reuses a running `--keep` stack seeded from
 * the same fixture; otherwise starts one in a fresh temp home, restored from the seeded-home
 * cache when this fixture was seeded before (seeding runs five replayed turns: minutes).
 */
export async function ensureStack({ log = console.error } = {}) {
  const reused = await reusable();
  if (reused) {
    log(`parity: reusing upstream dev stack at ${reused.origin}`);
    return { stack: reused, started: false };
  }
  const stale = readStack();
  if (stale) stop(stale);
  fs.mkdirSync(STATE, { recursive: true });
  const cache = path.join(STATE, `seeded-${seedHash}`);
  if (!fs.existsSync(path.join(cache, "threads.json"))) {
    // A home this fixture was seeded into before a later step failed is picked up from there.
    const marker = path.join(HOME, "parity-seeded.json");
    let stack = fs.existsSync(marker) ? JSON.parse(fs.readFileSync(marker, "utf8")) : null;
    if (stack?.seedHash !== seedHash) {
      prepareHome();
      log(`parity: seeding a fresh upstream home (${HOME}; logs in ${STATE}/*.log); this takes minutes`);
      stack = await launch();
      try {
        seed(stack);
        fs.writeFileSync(marker, JSON.stringify({ seedHash, threads: stack.threads }));
      } finally {
        stop(stack);
      }
    }
    await rewrite(stack);
    fs.rmSync(path.join(HOME, "userdata/server-runtime.json"), { force: true });
    for (const old of fs.readdirSync(STATE).filter((n) => n.startsWith("seeded-"))) {
      fs.rmSync(path.join(STATE, old), { recursive: true, force: true });
    }
    fs.cpSync(HOME, cache, { recursive: true });
    fs.writeFileSync(path.join(cache, "threads.json"), JSON.stringify(stack.threads));
  }
  assertIsolated(HOME);
  fs.rmSync(HOME, { recursive: true, force: true });
  fs.cpSync(cache, HOME, { recursive: true });
  log(`parity: starting upstream dev stack (state ${HOME})`);
  const stack = await launch();
  stack.threads = JSON.parse(fs.readFileSync(path.join(cache, "threads.json"), "utf8"));
  stack.seedHash = seedHash;
  fs.writeFileSync(STACK, JSON.stringify(stack, null, 2), { mode: 0o600 });
  return { stack, started: true };
}

/** Stops the process groups recorded in `stack` (only ones this module started). */
export function stop(stack = readStack()) {
  if (!stack) return;
  const ours = (stack.pids ?? []).filter(alive);
  for (const pid of ours) {
    try {
      process.kill(-pid, "SIGTERM");
    } catch {}
  }
  const end = Date.now() + 8000;
  while (Date.now() < end && ours.some(alive)) execFileSync("sleep", ["0.2"]);
  for (const pid of ours) {
    try {
      process.kill(-pid, "SIGKILL");
    } catch {}
  }
  fs.rmSync(STACK, { force: true });
}
