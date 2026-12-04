// An isolated upstream T3 Code dev stack (server + Vite) for captures, seeded from
// parity/fixture.json (seed.mjs). Safety: its state lives in a fresh temp dir, never ~/.t3 (see
// env.mjs); only process groups this module started are ever signalled.
import { spawn, execFileSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { HOME, STATE, UPSTREAM, childEnv, fixture, sleep } from "./env.mjs";
import { restoreLive, rewrite, seed } from "./seed.mjs";

export { ROOT, UPSTREAM, fixture } from "./env.mjs";
const STACK = path.join(STATE, "stack.json");
const BASE_WEB_PORT = 5733; // mirror of dev-runner.ts
// The replay agent stands in for every model; real providers are off so nothing paid runs.
// Mirror of REAL_PROVIDERS in upstream scripts/scenarios/start-app.ts.
const REAL_PROVIDERS = ["codex", "claudeAgent", "cursor", "muse", "pi", "opencode", "antigravity"];

// Bump when seeding or `rewrite` changes what a seeded home holds.
const SEED_VERSION = 3;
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

/**
 * A seeded stack and whether this call started it. Reuses a running `--keep` stack seeded from
 * the same fixture; otherwise starts one in a fresh temp home, restored from the seeded-home
 * cache when this fixture was seeded before (seeding plays a replayed turn per thread: minutes).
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
  if (!fs.existsSync(path.join(cache, "live.json"))) {
    // A home this fixture was seeded into before a later step failed is picked up from there.
    const marker = path.join(HOME, "parity-seeded.json");
    let seeded = fs.existsSync(marker) ? JSON.parse(fs.readFileSync(marker, "utf8")) : null;
    if (seeded?.seedHash !== seedHash) {
      prepareHome();
      log(`parity: seeding a fresh upstream home (${HOME}; logs in ${STATE}/*.log); this takes minutes`);
      const stack = await launch();
      try {
        seeded = { seedHash, ...(await seed()) };
        fs.writeFileSync(marker, JSON.stringify(seeded));
      } finally {
        stop(stack);
      }
    }
    const live = rewrite(seeded);
    fs.rmSync(marker, { force: true });
    fs.rmSync(path.join(HOME, "userdata/server-runtime.json"), { force: true });
    for (const old of fs.readdirSync(STATE).filter((n) => n.startsWith("seeded-"))) {
      fs.rmSync(path.join(STATE, old), { recursive: true, force: true });
    }
    fs.cpSync(HOME, cache, { recursive: true });
    fs.writeFileSync(path.join(cache, "threads.json"), JSON.stringify(seeded.threads));
    fs.writeFileSync(path.join(cache, "live.json"), JSON.stringify(live));
  }
  assertIsolated(HOME);
  fs.rmSync(HOME, { recursive: true, force: true });
  fs.cpSync(cache, HOME, { recursive: true });
  log(`parity: starting upstream dev stack (state ${HOME})`);
  const stack = await launch();
  stack.threads = JSON.parse(fs.readFileSync(path.join(cache, "threads.json"), "utf8"));
  try {
    await restoreLive(stack, JSON.parse(fs.readFileSync(path.join(cache, "live.json"), "utf8")));
  } catch (e) {
    stop(stack);
    throw e;
  }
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
