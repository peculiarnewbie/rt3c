// Records the frames in this folder from a live upstream server. See ../../README.md ("Fixtures").
//
//   node capture.mjs <port> <bearer-token-file> <server-base-dir>
//
// Run it against a server started on a throwaway --base-dir, never the T3 Code install you use.
// Frames are written next to this file after `sanitize`: host, user, home and base-dir paths,
// e-mail addresses, account ids and UUIDs are replaced, and long lists are cut to a few items.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { randomUUID } from "node:crypto";
import os from "node:os";
import path from "node:path";

const [port, tokenFile, baseDir] = process.argv.slice(2);
if (!baseDir) throw new Error("usage: node capture.mjs <port> <bearer-token-file> <server-base-dir>");
const outDir = path.dirname(new URL(import.meta.url).pathname);
mkdirSync(outDir, { recursive: true });

// ---- sanitize ----------------------------------------------------------------------------

const MAX_ITEMS = 4;
const user = os.userInfo().username;
const host = os.hostname();
const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const replacements = [
  // The base dir's parent, so a project folder next to it is covered too.
  [new RegExp(escape(path.dirname(path.resolve(baseDir))), "g"), "/tmp/t3-fixture"],
  [new RegExp(escape(os.homedir()), "g"), "/home/user"],
  [/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[a-z]{2,}/g, "user@example.com"],
  [/\.tail[0-9a-f]+\.ts\.net/g, ".tailnet.ts.net"],
  [new RegExp(`\\b${escape(host)}\\b`, "g"), "devbox"],
  [new RegExp(`\\b${escape(user)}\\b`, "g"), "user"],
];
const uuids = new Map();
const UUID = /\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b/g;
const fakeUuid = (u) => {
  if (!uuids.has(u)) uuids.set(u, `00000000-0000-4000-8000-${String(uuids.size + 1).padStart(12, "0")}`);
  return uuids.get(u);
};

function sanitize(v) {
  if (typeof v === "string") {
    let s = v;
    for (const [re, to] of replacements) s = s.replace(re, to);
    return s.replace(UUID, fakeUuid);
  }
  if (Array.isArray(v)) return v.slice(0, MAX_ITEMS).map(sanitize);
  if (v && typeof v === "object") {
    const out = {};
    for (const [k, x] of Object.entries(v)) out[k] = sanitize(x);
    return out;
  }
  return v;
}

// ---- capture -----------------------------------------------------------------------------

const token = readFileSync(tokenFile, "utf8").trim();
const { ticket } = await (
  await fetch(`http://127.0.0.1:${port}/api/auth/websocket-ticket`, {
    method: "POST",
    headers: { authorization: `Bearer ${token}` },
  })
).json();

// The query upstream's client-runtime adds (connection/compatibility.ts).
const query = new URLSearchParams({
  orchestrationProtocol: "2",
  clientCapabilities: "settingsSecretReferences,httpUsageLimitSources",
  wsTicket: ticket,
});
const ws = new WebSocket(`ws://127.0.0.1:${port}/ws?${query}`);
await new Promise((ok, err) => {
  ws.onopen = ok;
  ws.onerror = err;
});

let next = 1;
const waiters = new Map();
ws.onmessage = (ev) => {
  const frame = JSON.parse(String(ev.data));
  if (frame._tag === "Ping") return ws.send(JSON.stringify({ _tag: "Pong" }));
  const w = waiters.get(String(frame.requestId ?? ""));
  if (!w) return;
  w.frames.push(frame);
  if (frame._tag === "Chunk") ws.send(JSON.stringify({ _tag: "Ack", requestId: frame.requestId }));
  const chunks = w.frames.filter((f) => f._tag === "Chunk").length;
  if (frame._tag === "Exit" || (w.stopAfterChunks && chunks >= w.stopAfterChunks)) w.done();
};

function call(tag, payload, { stopAfterChunks, timeoutMs = 8000 } = {}) {
  const id = String(next++);
  return new Promise((resolve) => {
    const w = { frames: [], stopAfterChunks };
    w.done = () => {
      if (!waiters.delete(id)) return;
      if (stopAfterChunks) ws.send(JSON.stringify({ _tag: "Interrupt", requestId: id }));
      resolve(w.frames);
    };
    waiters.set(id, w);
    setTimeout(w.done, timeoutMs);
    ws.send(JSON.stringify({ _tag: "Request", id, tag, payload, headers: [] }));
  });
}

function save(name, tag, frames) {
  const file = { tag, frames: sanitize(frames) };
  writeFileSync(path.join(outDir, `${name}.json`), JSON.stringify(file, null, 1) + "\n");
  console.log(name, frames.map((f) => f._tag + (f.exit ? `:${f.exit._tag}` : "")).join(" "));
}

save("server.getConfig", "server.getConfig", await call("server.getConfig", {}));
save("server.getSettings", "server.getSettings", await call("server.getSettings", {}));
save("server.probe", "server.probe", await call("server.probe", {}));
const scratch = await call("projects.ensureScratch", {});
save("projects.ensureScratch", "projects.ensureScratch", scratch);
const threadId = randomUUID();
const created = await call("orchestration.dispatchCommand", {
  type: "thread.create",
  createdBy: "user",
  creationSource: "web",
  commandId: randomUUID(),
  threadId,
  projectId: scratch.at(-1)?.exit?.value?.projectId,
  title: "Fixture thread",
  modelSelection: { instanceId: "codex", model: "gpt-5-codex" },
  runtimeMode: "full-access",
  interactionMode: "default",
  branch: null,
  worktreePath: null,
});
save("orchestration.dispatchCommand", "orchestration.dispatchCommand", created);
const stream = { stopAfterChunks: 2, timeoutMs: 4000 };
save("orchestration.subscribeShell", "orchestration.subscribeShell", await call("orchestration.subscribeShell", {}, stream));
save("orchestration.subscribeThread", "orchestration.subscribeThread", await call("orchestration.subscribeThread", { threadId }, stream));
save("subscribeServerLifecycle", "subscribeServerLifecycle", await call("subscribeServerLifecycle", {}, stream));
// A typed failure, and a payload the server rejects (`Struct({})` given `null`).
const missing = { threadId: "no-such-thread" };
save("failure.getThreadProjection", "orchestration.getThreadProjection", await call("orchestration.getThreadProjection", missing));
save("failure.badPayload", "server.getConfig", await call("server.getConfig", null));
ws.close();
process.exit(0);
