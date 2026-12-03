// Cheap checks every card must pass before review: `node scripts/guardrails.mjs [--base main]`.
// With --base, also checks the branch only touched what a card may touch.
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, statSync, existsSync } from "node:fs";
import { join, dirname, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const errors = [];
const walk = (dir) => readdirSync(dir).flatMap((n) => {
  const p = join(dir, n);
  if (n === "target" || n === "node_modules" || n.startsWith(".")) return [];
  return statSync(p).isDirectory() ? walk(p) : [p];
});

// 1. File size: 800 lines per Rust file, so no file becomes a merge hotspot.
for (const f of walk(root).filter((f) => f.endsWith(".rs"))) {
  const lines = readFileSync(f, "utf8").split("\n").length;
  if (lines > 800) errors.push(`${relative(root, f)}: ${lines} lines (max 800); split it into modules`);
}

// 2. Features depend only on rune, rune-kit, t3-kernel, t3-ui and small crates, never on each other.
for (const id of readdirSync(join(root, "features"))) {
  const toml = join(root, "features", id, "Cargo.toml");
  if (!existsSync(toml)) continue;
  const text = readFileSync(toml, "utf8");
  if (!text.includes(`name = "t3-feature-${id}"`)) errors.push(`features/${id}: package must be named t3-feature-${id}`);
  for (const m of text.matchAll(/^(t3-feature-[a-z0-9-]+|t3-wire|rt3c)\s*=/gm)) {
    errors.push(`features/${id}: must not depend on ${m[1]} (features talk through t3-kernel only)`);
  }
  const lib = readFileSync(join(root, "features", id, "src", "lib.rs"), "utf8");
  for (const item of ["pub const FEATURES", "pub const SCENES"]) {
    if (!lib.includes(item)) errors.push(`features/${id}/src/lib.rs: missing \`${item}\``);
  }
  if (/\bunsafe\b/.test(lib)) errors.push(`features/${id}: no unsafe`);
  if (!lib.includes(`"${id}-default"`)) errors.push(`features/${id}/src/lib.rs: SCENES needs a "${id}-default" scene`);
}

// 3. Generated feature list is current.
try { execFileSync("node", [join(root, "scripts/sync-features.mjs"), "--check"], { stdio: "pipe" }); }
catch { errors.push("apps/desktop feature list is stale: run node scripts/sync-features.mjs"); }

// 4. Scope: a card branch touches only its own feature folder (and its card file).
const base = process.argv[process.argv.indexOf("--base") + 1];
if (process.argv.includes("--base") && base) {
  const changed = execFileSync("git", ["diff", "--name-only", `${base}...HEAD`], { cwd: root, encoding: "utf8" })
    .split("\n").filter(Boolean);
  const card = process.env.CARD && JSON.parse(readFileSync(join(root, "parity/ledger.json"), "utf8"))
    .cards.find((c) => c.id === process.env.CARD);
  const allowed = card ? card.writes : null;
  for (const f of changed) {
    const ok = allowed
      ? allowed.some((a) => f === a || f.startsWith(a.endsWith("/") ? a : a + "/"))
        || f.startsWith("apps/desktop/src/features_gen.rs") || f === "apps/desktop/Cargo.toml" || f === "Cargo.lock"
      : true;
    if (!ok) errors.push(`${f}: outside this card's write scope (${allowed.join(", ")})`);
  }
}

if (errors.length) { console.error(errors.map((e) => `✗ ${e}`).join("\n")); process.exit(1); }
console.log("guardrails: ok");
