# Running the swarm

The work is a queue of cards in `parity/ledger.json`. A card names the upstream files to port, the only paths its branch may change, the cards it waits for, and what "done" looks like.

## Tiers

- **strong**: foundation that later cards build on (wire protocol, connection runtime, model fields, the parity rig). Run with a capable model; review closely.
- **swarm**: one feature folder or one primitive file, fixture data only. Sized for a cheap model (DeepSeek V4.1 Flash, `max`).

## The loop

1. `node scripts/cards.mjs ready --tier swarm` lists cards that can start.
2. For each, mark it `doing` and start an agent in its own worktree off `main` with `node scripts/cards.mjs brief <ID>` as the whole prompt. In T3 Code, run this from an orchestrator thread in the rt3c project (`delegate_task` only starts children in the calling thread's project): `delegate_task` with `isolation: "worktree"`, and target provider `opencode`, model `opencode-go/deepseek-v4.1-flash`, option `variant: max` for swarm cards, or `claudeAgent` / `claude-opus-5-5` for strong cards. Up to 20 per batch. Strong cards may have a hand-written brief in `parity/cards/<ID>.md`, which `brief` prints instead of the generated one.
3. When an agent finishes, check its branch with `CARD=<ID> node scripts/guardrails.mjs --base main` and `flock /home/bolt/git/rt3c/target/build.lock cargo build -p rt3c` (one build at a time on this machine), and look at its scenes' snapshots. Mark it `review`.
4. A reviewer (a stronger model or a person) compares the snapshots with upstream and merges. After merging, run `node scripts/sync-features.mjs` on `main` and commit, then mark the card `done`.
5. A card that fails goes back to `todo` with the failure appended to its brief on the next attempt. A card whose agent reports "Blocked on" becomes `blocked`, and the blocker becomes a new strong card.

Merges don't conflict because every card writes to its own folder or file. The only shared generated files (`features_gen.rs`, the feature block in `apps/desktop/Cargo.toml`) are rewritten by `sync-features.mjs` after each merge rather than merged by hand.

## Adding cards

Edit `parity/ledger.src.mjs` and run `node parity/ledger.src.mjs`. Statuses are kept. Keep swarm cards to one region and a handful of upstream files. If a card needs a model field or a primitive that doesn't exist yet, give it a dependency on a strong card that adds it rather than letting the swarm card reach outside its folder.

## Following upstream

`UPSTREAM` pins the T3 Code SHA the cards were written against. To move it: check out the new SHA at `../refs/t3code-upstream`, list what changed under `apps/web/src`, `packages/client-runtime` and `packages/contracts` since the old pin, regenerate `contract/contract.json` with `node contract/export.ts`, and add cards for the changes that affect what a user sees.
