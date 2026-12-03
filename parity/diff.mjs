#!/usr/bin/env node
// Diffs rt3c against the web captures: `node parity/diff.mjs <case|all>`.
// Needs parity/out/<case>/web.png from capture.mjs and a built rt3c (`cargo build -p rt3c`).
// Writes parity/out/<case>/{rune,diff}.png and result.json, and parity/out/summary.md.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { CASES, SIZE, resolveCases } from "./cases.mjs";
import { crop, decodePng, diffImages, encodePng } from "./lib/png.mjs";
import { ROOT } from "./lib/upstream.mjs";

const names = resolveCases(process.argv.slice(2).filter((a) => !a.startsWith("--")));
const bin = process.env.RT3C_BIN ?? path.join(ROOT, "target/debug/rt3c");
const outRoot = path.join(ROOT, "parity/out");
const snaps = new Map();

function snap(scene) {
  if (!snaps.has(scene)) {
    const file = path.join(outRoot, `.rune-${scene ?? "start"}.png`);
    fs.mkdirSync(outRoot, { recursive: true });
    execFileSync(
      bin,
      [
        "--snap", file,
        ...(scene ? ["--scene", scene] : []),
        "--size", `${SIZE.width}x${SIZE.height}`, "--scale", "1",
      ],
      { stdio: ["ignore", "ignore", "inherit"] },
    );
    snaps.set(scene, decodePng(fs.readFileSync(file)));
    fs.rmSync(file);
  }
  return snaps.get(scene);
}

const rows = [];
for (const name of names) {
  const dir = path.join(outRoot, name);
  const webFile = path.join(dir, "web.png");
  if (!fs.existsSync(webFile)) {
    console.error(`${name}: no web capture; run node parity/capture.mjs ${name}`);
    process.exitCode = 1;
    continue;
  }
  const web = decodePng(fs.readFileSync(webFile));
  const meta = JSON.parse(fs.readFileSync(path.join(dir, "web.json"), "utf8"));
  const full = snap(CASES[name].scene);
  const rune = meta.clip ? crop(full, meta.clip) : full;
  const { stats, image } = diffImages(web, rune);
  fs.writeFileSync(path.join(dir, "rune.png"), encodePng(rune));
  fs.writeFileSync(path.join(dir, "diff.png"), encodePng(image));
  fs.writeFileSync(path.join(dir, "result.json"), JSON.stringify({ case: name, ...stats }, null, 2));
  rows.push({ name, ...stats });
  console.log(`${name}: ${stats.diffPct}% of pixels differ (mean channel delta ${stats.meanChannelDelta})`);
}

const table = [
  "| case | diff % | mean Δ | size |",
  "| --- | --- | --- | --- |",
  ...rows.map(
    (r) => `| ${r.name} | ${r.diffPct} | ${r.meanChannelDelta} | ${r.width}x${r.height}${r.sizeMismatch ? " (sizes differ)" : ""} |`,
  ),
].join("\n");
fs.writeFileSync(path.join(outRoot, "summary.md"), `${table}\n\nImages: parity/out/<case>/{web,rune,diff}.png\n`);
