#!/usr/bin/env node
// Upstream's Replay (dev) ACP agent behind a pass-through that can change how a turn ends.
// Seeding points the devReplay provider at it (`node replay-proxy.mjs <dev-replay-agent.ts>
// <mode file> <marker>`); initialize, sessions, models and every replayed frame are the real
// agent's. At each `session/prompt` it reads the mode file:
//   pass  the turn plays and ends as recorded;
//   hold  the turn plays, but its end is withheld, so it is still running (Working);
//   fail  the prompt is answered with an error, as when a provider fails a turn (Failed).
import { spawn } from "node:child_process";
import fs from "node:fs";
import readline from "node:readline";

const [agent, modeFile, marker] = process.argv.slice(2);
// Lets seeding see that the server now starts agents through this.
if (marker) fs.appendFileSync(marker, `${process.pid}\n`);
const FAILURE = "The agent stopped before finishing this turn.";

const send = (message) => process.stdout.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`);
const held = new Set(); // ids of prompts whose response is withheld

const child = spawn(process.execPath, [agent], { stdio: ["pipe", "pipe", "inherit"] });
child.on("exit", (code) => process.exit(code ?? 1));
readline.createInterface({ input: child.stdout, crlfDelay: Infinity }).on("line", (line) => {
  try {
    const message = JSON.parse(line);
    if (message.method === undefined && held.has(String(message.id))) return;
  } catch {}
  process.stdout.write(`${line}\n`);
});

readline.createInterface({ input: process.stdin, crlfDelay: Infinity }).on("line", (line) => {
  let message = null;
  try {
    message = JSON.parse(line);
  } catch {}
  if (message?.method === "session/prompt" && message.id != null) {
    const mode = fs.readFileSync(modeFile, "utf8").trim();
    if (mode === "fail") return send({ id: message.id, error: { code: -32603, message: FAILURE } });
    if (mode === "hold") held.add(String(message.id));
  }
  child.stdin.write(`${line}\n`);
});
process.stdin.on("end", () => child.stdin.end());
