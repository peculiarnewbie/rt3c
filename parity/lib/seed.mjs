// Seeds an isolated upstream home to look like parity/fixture.json, with upstream's own CLI and
// its free Replay (dev) provider, then edits projection rows (what clients read) for what a
// replay can't say: when each thread happened, the fixture's reply text, sidebar sections.
//
// Thread status comes from how its turn really ended, through replay-proxy.mjs:
//   idle         the turn ends as recorded (Done when the fixture marks it `unseen`);
//   failed       the provider answers the prompt with an error: a failed run;
//   needs-input  the `question` replay asks the user and waits: a pending user-input request;
//   running      the turn plays but never ends: a running run.
// A server stopping or starting ends every turn still in flight (ProviderRuntimeRecoveryService:
// runs are terminalized, open requests cancelled), so the rows of the last two are snapshotted
// while the seeding server holds them and written back once the capture server's startup
// recovery is done (`restoreLive`), before any client reads them.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { HOME, STATE, childEnv, cli, fixture, sleep, t3 } from "./env.mjs";

const PROXY = path.join(path.dirname(fileURLToPath(import.meta.url)), "replay-proxy.mjs");
const MODE_FILE = path.join(HOME, "replay-mode");
const PROXY_MARKER = path.join(HOME, "replay-proxy.pids");
const SETTINGS = path.join(HOME, "userdata/settings.json");
const DB = path.join(HOME, "userdata/statev2.sqlite");
const THREADS = "orchestration_v2_projection_threads";

// Per fixture status: what the proxy does with the turn, and how `t3 thread start --wait` exits
// (0 done, 1 failed, 2 waiting for an answer; null: started without waiting).
const TURN = {
  idle: { mode: "pass", exit: 0 },
  failed: { mode: "fail", exit: 1 },
  "needs-input": { mode: "pass", exit: 2 },
  running: { mode: "hold", exit: null },
};
/** Statuses that only exist while a server holds the turn in flight. */
const LIVE = new Set(["needs-input", "running"]);
for (const t of fixture.threads) {
  if (!TURN[t.status]) throw new Error(`${t.id}: unknown status "${t.status}"`);
}

function openDb(readOnly = false) {
  const db = new DatabaseSync(DB, { readOnly });
  db.exec("PRAGMA busy_timeout = 10000");
  return db;
}

/** Tables with a `thread_id` column: `{ name, cols, key }`, `key` the primary key or rowid. */
function threadTables(db, filter) {
  return db
    .prepare("SELECT name, sql FROM sqlite_schema WHERE type='table' AND name LIKE 'orchestration_v2_%'")
    .all()
    .filter((t) => filter(t.name))
    .map(({ name, sql }) => {
      const info = db.prepare(`PRAGMA table_info(${name})`).all();
      const pk = info.filter((c) => c.pk > 0).sort((a, b) => a.pk - b.pk).map((c) => c.name);
      const rowid = !/WITHOUT\s+ROWID/i.test(sql);
      return { name, cols: info.map((c) => c.name), key: pk.length ? pk : ["_rowid"], rowid };
    })
    .filter((t) => t.cols.includes("thread_id"));
}
const projectionTables = (db) => threadTables(db, (n) => n.startsWith("orchestration_v2_projection_"));
// What a live turn changes. The item counts are kept by triggers on turn items and runs; the
// event log, receipts and outbox stay as they are.
const liveTables = (db) =>
  threadTables(
    db,
    (n) =>
      (n.startsWith("orchestration_v2_projection_") && !n.endsWith("_item_counts")) ||
      n === "orchestration_v2_turn_item_positions",
  );

function readRows(db, tables, threadId) {
  return Object.fromEntries(
    tables.map((t) => [
      t.name,
      db.prepare(`SELECT ${t.rowid ? "rowid AS _rowid, " : ""}* FROM ${t.name} WHERE thread_id = ?`).all(threadId),
    ]),
  );
}

/**
 * Makes `rows` of `table` read `wanted`: updates changed columns of rows with the same key,
 * inserts missing ones and, with `prune`, deletes rows `wanted` lacks.
 */
function writeRows(db, table, rows, wanted, { prune }) {
  const keyOf = (r) => JSON.stringify(table.key.map((k) => r[k]));
  const where = table.key.map((k) => `${k === "_rowid" ? "rowid" : k} IS ?`).join(" AND ");
  const have = new Map(rows.map((r) => [keyOf(r), r]));
  const want = new Map(wanted.map((r) => [keyOf(r), r]));
  for (const [k, r] of have) {
    if (prune && !want.has(k)) db.prepare(`DELETE FROM ${table.name} WHERE ${where}`).run(...table.key.map((c) => r[c]));
  }
  for (const [k, r] of want) {
    const old = have.get(k);
    if (!old) {
      const cols = [...(table.rowid ? ["_rowid"] : []), ...table.cols];
      db.prepare(
        `INSERT INTO ${table.name} (${cols.map((c) => (c === "_rowid" ? "rowid" : c)).join(", ")}) VALUES (${cols.map(() => "?").join(", ")})`,
      ).run(...cols.map((c) => r[c]));
      continue;
    }
    const changed = table.cols.filter((c) => r[c] !== old[c]);
    if (!changed.length) continue;
    db.prepare(`UPDATE ${table.name} SET ${changed.map((c) => `${c} = ?`).join(", ")} WHERE ${where}`)
      .run(...changed.map((c) => r[c]), ...table.key.map((c) => old[c]));
  }
}

/** Starts agents through replay-proxy.mjs: same agent, same models, turn endings by mode. */
async function routeReplayThroughProxy() {
  // The server writes the devReplay instance into its settings at startup.
  let settings;
  for (let i = 0; ; i++) {
    settings = JSON.parse(fs.readFileSync(SETTINGS, "utf8"));
    if (settings.providerInstances?.devReplay?.config?.commandArgs?.length) break;
    if (i > 200) throw new Error("the server never configured the devReplay provider");
    await sleep(300);
  }
  const config = settings.providerInstances.devReplay.config;
  fs.writeFileSync(MODE_FILE, "pass\n");
  fs.rmSync(PROXY_MARKER, { force: true });
  config.commandArgs = [PROXY, config.commandArgs[0], MODE_FILE, PROXY_MARKER];
  fs.writeFileSync(SETTINGS, JSON.stringify(settings, null, 2));
  // The server watches its settings; the new instance probes its agent (the proxy) at once.
  for (let i = 0; !fs.existsSync(PROXY_MARKER); i++) {
    if (i > 200) throw new Error("the server never started the replay proxy");
    await sleep(300);
  }
}

/** With the server stopped: devReplay starts upstream's agent directly again. */
function routeReplayDirectly() {
  const settings = JSON.parse(fs.readFileSync(SETTINGS, "utf8"));
  const config = settings.providerInstances?.devReplay?.config;
  if (config?.commandArgs?.[0] !== PROXY) return;
  config.commandArgs = [config.commandArgs[1]];
  fs.writeFileSync(SETTINGS, JSON.stringify(settings, null, 2));
  fs.rmSync(MODE_FILE, { force: true });
  fs.rmSync(PROXY_MARKER, { force: true });
}

/** A held turn has played once the thread has an assistant message and its rows stop changing. */
async function untilHeldTurnPlayed(threadId) {
  let last = null;
  for (let i = 0; i < 240; i++) {
    await sleep(500);
    const db = openDb(true);
    const replied = db
      .prepare("SELECT 1 FROM orchestration_v2_projection_messages WHERE thread_id = ? AND role = 'assistant'")
      .get(threadId);
    const now = replied ? JSON.stringify(readRows(db, liveTables(db), threadId)) : null;
    db.close();
    if (now && now === last) return;
    last = now;
  }
  throw new Error(`${threadId}: the held turn never finished playing`);
}

/**
 * Adds the fixture's projects and plays one turn per thread on the running seeding server.
 * Returns the fixture thread ids mapped to upstream ids, and the raw rows of the threads whose
 * turn is still in flight.
 */
export async function seed() {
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
  await routeReplayThroughProxy();
  const threads = {};
  // Oldest first, so the server's own ordering matches the fixture's before timestamps are set.
  for (const t of [...fixture.threads].sort((a, b) => b.minsAgo - a.minsAgo)) {
    const turn = TURN[t.status];
    fs.writeFileSync(MODE_FILE, `${turn.mode}\n`);
    const args = [
      "thread", "start", workspaces[t.project], t.message ?? t.title,
      "--title", t.title, "--provider", "devReplay", "--model", t.replay ?? "multi-turn",
      ...(turn.exit === null ? [] : ["--wait"]), "--json",
    ];
    let r;
    // Until the (re)started provider has listed its models, it only advertises "default".
    for (let i = 0; (r = t3(args)).status !== 0 && /Advertised models: default\./.test(r.stderr); i++) {
      if (i > 100) throw new Error(`${t.id}: devReplay never listed its models`);
      await sleep(500);
    }
    const id = (r.stdout.match(/"threadId":"([^"]+)"/) ?? [])[1];
    if (!id || r.status !== (turn.exit ?? 0)) {
      throw new Error(`${t.id}: expected exit ${turn.exit ?? 0}, got ${r.status}: ${r.stderr || r.stdout}`);
    }
    threads[t.id] = id;
    if (turn.mode === "hold") await untilHeldTurnPlayed(id);
  }
  const db = openDb(true);
  const tables = liveTables(db);
  const live = Object.fromEntries(
    fixture.threads.filter((t) => LIVE.has(t.status)).map((t) => [t.id, readRows(db, tables, threads[t.id])]),
  );
  db.close();
  return { threads, live };
}

const REPLIED = "first fixture turn complete"; // what the multi-turn replay answers first
const ISO = /\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z/g;
const INDEFINITE = "9999-12-31T23:59:59.000Z"; // upstream INDEFINITE_SNOOZE_UNTIL
const MIN = 60_000;

/**
 * The rows of fixture thread `t` as the fixture has them: every timestamp moved so its last
 * activity (the thread row's `updated_at`) is `minsAgo` before `now`, the replayed reply swapped
 * for the fixture's, and the thread's last visit, pin, snooze or settle written.
 */
function fixtureRows(t, rowsByTable) {
  const now = Date.parse(fixture.now);
  const at = now - t.minsAgo * MIN;
  const delta = at - Date.parse(rowsByTable[THREADS][0].updated_at);
  const shift = (v) =>
    typeof v !== "string"
      ? v
      : v.replace(ISO, (iso) => new Date(Date.parse(iso) + delta).toISOString()).replaceAll(REPLIED, t.reply ?? REPLIED);
  const out = {};
  for (const [table, rows] of Object.entries(rowsByTable)) {
    out[table] = rows.map((r) => Object.fromEntries(Object.entries(r).map(([k, v]) => [k, k === "_rowid" ? v : shift(v)])));
  }
  // After the shift, so it leaves these alone. A thread the user hasn't seen since its run
  // ended reads Done (or Failed); t3_kernel::fixture's `unseen`.
  for (const row of out[THREADS]) {
    const payload = JSON.parse(row.payload_json);
    payload.lastVisitedAt = new Date(at + (t.unseen ? -MIN : MIN)).toISOString();
    const since = new Date(at).toISOString();
    if (t.section === "pinned") Object.assign(payload, { pinnedAt: since, pinOrderKey: null });
    else if (t.section === "snoozed") Object.assign(payload, { snoozedUntil: INDEFINITE, snoozedAt: since });
    else if (t.section === "settled") Object.assign(payload, { settledOverride: "settled", settledAt: since });
    else if (t.section) throw new Error(`${t.id}: unknown section "${t.section}"`);
    row.payload_json = JSON.stringify(payload);
  }
  return out;
}

/**
 * With the server stopped: rewrites the projection rows (what clients read) to the fixture, as
 * upstream's sqlite-fixtures guide says to for visual fixtures; the event log is left alone.
 * Returns the in-flight threads' snapshot rewritten the same way, for `restoreLive`.
 */
export function rewrite({ threads, live }) {
  routeReplayDirectly();
  const db = openDb();
  const tables = projectionTables(db);
  db.exec("BEGIN");
  for (const t of fixture.threads) {
    const rows = readRows(db, tables, threads[t.id]);
    const wanted = fixtureRows(t, rows);
    for (const table of tables) writeRows(db, table, rows[table.name], wanted[table.name], { prune: false });
  }
  const projectTime = new Date(Date.parse(fixture.now) - 30 * 24 * 3600_000).toISOString();
  db.prepare("UPDATE projection_projects SET created_at = ?, updated_at = ?").run(projectTime, projectTime);
  db.exec("COMMIT");
  db.close();
  return Object.fromEntries(
    Object.entries(live).map(([id, rows]) => [id, fixtureRows(fixture.threads.find((t) => t.id === id), rows)]),
  );
}

const runStatuses = (db, threadId) =>
  db.prepare("SELECT run_id, status FROM orchestration_v2_projection_runs WHERE thread_id = ? ORDER BY ordinal").all(threadId);

/**
 * On the capture server, once its startup recovery has ended the in-flight turns: writes their
 * rows back as the seeding server held them (rewritten by `rewrite`). Nothing but a client acts
 * on a turn afterwards, and clients only connect after this.
 */
export async function restoreLive(stack, live) {
  if (!Object.keys(live).length) return;
  const log = path.join(STATE, "server.log");
  for (let i = 0; !fs.readFileSync(log, "utf8").includes("V2 orchestration recovery completed"); i++) {
    if (i > 400) throw new Error(`the server never finished its startup recovery (see ${log})`);
    await sleep(300);
  }
  const db = openDb();
  const tables = liveTables(db);
  db.exec("BEGIN IMMEDIATE");
  for (const [id, wanted] of Object.entries(live)) {
    const threadId = stack.threads[id];
    const rows = readRows(db, tables, threadId);
    for (const table of tables) writeRows(db, table, rows[table.name], wanted[table.name] ?? [], { prune: true });
  }
  db.exec("COMMIT");
  // Anything the server still had queued for these threads would show here.
  await sleep(2000);
  for (const [id, wanted] of Object.entries(live)) {
    const want = wanted["orchestration_v2_projection_runs"].map((r) => ({ run_id: r.run_id, status: r.status }));
    const got = runStatuses(db, stack.threads[id]);
    if (JSON.stringify(got) !== JSON.stringify(want)) {
      throw new Error(`${id}: the server changed its restored runs: ${JSON.stringify(got)}`);
    }
  }
  db.close();
}
