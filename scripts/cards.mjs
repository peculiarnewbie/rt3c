// The card queue for the swarm.
//
//   node scripts/cards.mjs ready [--tier swarm]   cards whose deps are done and that nobody holds
//   node scripts/cards.mjs brief <ID>             the full prompt to hand an agent for one card
//   node scripts/cards.mjs set <ID> <status>      todo | doing | review | done | blocked
//   node scripts/cards.mjs board                  every card with its status
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const ledgerPath = join(root, "parity/ledger.json");
const ledger = JSON.parse(readFileSync(ledgerPath, "utf8"));
const byId = new Map(ledger.cards.map((c) => [c.id, c]));
const [cmd, arg, arg2] = process.argv.slice(2);
const STATUSES = ["todo", "doing", "review", "done", "blocked"];

const isReady = (c) => c.status === "todo" && c.deps.every((d) => byId.get(d)?.status === "done");

function brief(c) {
	const upstream = ledger.upstream;
	const example = c.id.startsWith("UI-")
		? "crates/t3-ui/src/primitives/base.rs (how a primitive is shaped)"
		: "features/sidebar/ (the worked example: FEATURES, SCENES, a state slot, intents)";
	const id = c.id.replace(/^(F|UI)-/, "");
	const ui = c.id.startsWith("UI-");
	const scene = ui ? "ui-gallery" : `${id}-default`;
	const generated = ui
		? ""
		: `\nAlso allowed: apps/desktop/src/features_gen.rs, the feature block of apps/desktop/Cargo.toml and
Cargo.lock, which change when you run \`node scripts/sync-features.mjs\` after creating your folder.`;
	const look = ui
		? `- \`target/debug/rt3c --snap /tmp/${c.id}.png --scene ui-gallery --size 700x900\` renders it; look at the PNG
  and fix what differs from upstream. Do the same with \`--scene ui-gallery-light\`.`
		: `- SCENES has "${scene}" plus one scene per state worth seeing (empty, long text, many items).
- \`target/debug/rt3c --snap /tmp/${c.id}.png --scene ${scene}\` renders it; look at the PNG and fix what
  differs from upstream. Also check \`--scene light\`.`;
	const region = c.region
		? `- Your feature draws in Region::${c.region}.${["ChatHeader", "Timeline", "Composer"].includes(c.region) ? " Draw nothing (return None) when no thread is selected, unless the card says otherwise." : ""}`
		: "";
	return `You are implementing one card of rt3c, T3 Code's client rewritten in Rust on the Rune UI framework.
Work only in this git worktree. Read AGENTS.md first; it is short and its rules are strict.
Upstream paths below are relative to /home/bolt/git/refs/t3code-upstream; every other path is relative to
the root of this worktree.

# Card ${c.id}: ${c.title}

## Setup (once, before building)
Rune takes many minutes to compile from scratch, so reuse the main checkout's build:
\`[ -d target ] || cp -a --reflink=auto /home/bolt/git/rt3c/target ./target\`
Several agents share this machine and only one Rust build may run at a time. Run EVERY cargo command
(build, check, test, run, clippy) under the shared lock, e.g.
\`flock /home/bolt/git/rt3c/target/build.lock cargo build -p rt3c\`. Waiting on it is normal: never end
your turn to wait for a build. Keep going until the card is committed or you are blocked.

## Port this upstream code (T3 Code at ${upstream.slice(0, 10)}, checked out at /home/bolt/git/refs/t3code-upstream)
${c.reads.map((r) => `- ${r}`).join("\n")}
Read these files fully before writing anything. Match what a user sees: layout, spacing, colours, text,
and behaviour. Ignore React-only plumbing (hooks, contexts, memoisation). Cite the upstream file in a
comment at the top of each file you write. Where upstream shows things rt3c has no data for yet,
build what you can and list the rest under "still differs".
The "Done means" list below is a summary written without the code open. Where a line contradicts the
upstream files, upstream wins: build what upstream does and say which line you overrode and why.
If upstream uses a colour, size or font that crates/t3-ui doesn't have yet, use the closest one there,
mark the spot \`// TODO(t3-ui): <upstream token, e.g. --message-surface>\`, and list it under "still
differs". Never write a literal colour or derive one by mixing palette colours.

## You may change only
${c.writes.map((w) => `- ${w}`).join("\n")}${generated}
Any other path fails review automatically. If you need something outside these paths (a new field on
the model, a primitive that does not exist, a new Intent), stop and write it under "Blocked on" in your
final message instead of working around it.

## Start from
- ${example}
- crates/t3-ui (palette, type_scale, primitives): use these for every colour, size and font.
- crates/t3-kernel (AppState, Model, Intent, Slots, Region): the only API a feature talks to.
${region}
- Rune's docs: /home/bolt/git/refs/rune/crates/rune/README.md (layout, virtual_rows, scroll, key routing).

## Done means all of these
${c.accept.map((a) => `- ${a}`).join("\n")}
- \`cargo build -p rt3c\` succeeds with no warnings from your files.
- \`CARD=${c.id} node scripts/guardrails.mjs --base main\` passes.
${look}
- \`target/debug/rt3c --tree /tmp/${c.id}.json --scene ${scene}\` shows your elements with roles and labels.

## Finish
Commit on this branch with a message like \`feat(${id}): <what a user can now do>\`.
End your reply with: what you built, the scene names, anything that still differs from upstream, and
"Blocked on" if anything stopped you.
`;
}

switch (cmd) {
	case "ready": {
		const tier = process.argv.includes("--tier") ? process.argv[process.argv.indexOf("--tier") + 1] : null;
		const ready = ledger.cards.filter((c) => isReady(c) && (!tier || c.tier === tier));
		for (const c of ready) console.log(`${c.id}\t${c.tier}\t${c.title}`);
		break;
	}
	case "brief": {
		const c = byId.get(arg);
		if (!c) throw new Error(`no card ${arg}`);
		// A hand-written brief (strong cards) wins over the generated one.
		const custom = join(root, "parity/cards", `${c.id}.md`);
		process.stdout.write(existsSync(custom) ? readFileSync(custom, "utf8") : brief(c));
		break;
	}
	case "set": {
		const c = byId.get(arg);
		if (!c || !STATUSES.includes(arg2)) throw new Error(`usage: set <ID> <${STATUSES.join("|")}>`);
		c.status = arg2;
		writeFileSync(ledgerPath, JSON.stringify(ledger, null, 2) + "\n");
		console.log(`${c.id}: ${arg2}`);
		break;
	}
	case "board": {
		for (const s of STATUSES) {
			const cs = ledger.cards.filter((c) => c.status === s);
			if (cs.length) console.log(`${s} (${cs.length}): ${cs.map((c) => c.id).join(" ")}`);
		}
		break;
	}
	default:
		console.log("usage: node scripts/cards.mjs ready|brief <ID>|set <ID> <status>|board");
}
