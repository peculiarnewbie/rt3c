# rt3c

rt3c is T3 Code's client rewritten in Rust on [Rune](https://github.com/anomalyco/rune), Anomaly's GPU UI framework. It talks to an unmodified T3 Code server over its WebSocket. It ships as a native desktop app (`apps/desktop`) and as the same app in a browser over WebGPU (`apps/web`).

The behaviour reference is upstream T3 Code at the SHA in `UPSTREAM`, checked out at `/home/bolt/git/refs/t3code-upstream`. When rt3c differs from it, upstream is right, unless the upstream behaviour is plainly a bug (say so in a comment).

Replicate the default T3 Code experience: what a new user sees with default settings. Settings → Labs experiments (the "boring sidebar" and the like) are out of scope; where upstream branches on a Labs setting, port the default branch only.

## Layout

| Path | What | Who changes it |
| --- | --- | --- |
| `features/<id>/` | One screen piece each (`t3-feature-<id>`): sidebar, composer, a settings page | One card each |
| `crates/t3-ui/` | Palette, type scale, primitives (`primitives/<name>.rs`, one per web `components/ui/<name>.tsx`) | A primitive card changes only its own file |
| `crates/t3-kernel/` | `AppState`, `Model` (what the server said), `Intent` (what a feature asks for), `Slots`, `Region`, fixture data | Strong-tier cards only |
| `crates/t3-wire/` | Effect RPC frames, WebSocket/DPoP transport, and hand-written lenient wire types | Strong-tier cards only |
| `apps/desktop/` | The shell: lays out regions, runs intents, scenes | Strong-tier cards only; its feature list is generated |
| `apps/web/` | wasm32 entry over `apps/desktop` | Strong-tier cards only |
| `parity/ledger.json` | The cards (generated from `parity/ledger.src.mjs`) | `scripts/cards.mjs` |

## How a feature works

Copy the shape of `features/sidebar/`:

- `pub const FEATURES: &[Feature]`: which `Region` it draws in, its order there and its `view` function. `view` returns `None` to draw nothing (a closed dialog).
- `pub const SCENES`: named starting states for snapshots. Every feature has `"<id>-default"`; add one per state worth looking at.
- UI state only this feature needs goes in its own `#[derive(Default)] struct` in `s.slots`.
- Read server data from `s.model`. Never write it.
- To change anything outside your slot, push an `Intent` (`s.send(Intent::SelectThread(id))`). Features never do networking or file access.
- Colours, sizes and fonts come from `t3_ui::palette(s.dark)`, `t3_ui::type_scale` and `t3_ui::primitives`. No literal colours or font sizes in features.
- A feature depends on `rune`, `rune-kit`, `t3-kernel` and `t3-ui` only. Never on another feature, `t3-wire` or `rt3c`.

After adding or renaming a feature folder, run `node scripts/sync-features.mjs`. It regenerates `apps/desktop/src/features_gen.rs` and the feature block of `apps/desktop/Cargo.toml`. Never edit those by hand.

## Rules

- Change only the paths your card lists. If you need something else (a model field, a primitive, an intent), stop and say so under "Blocked on". Don't work around it.
- Where your card's "Done means" contradicts the upstream code, upstream wins; say which line you overrode.
- A colour, size or font upstream uses that `crates/t3-ui` lacks: use the closest one there, mark it `// TODO(t3-ui): <upstream token>`, and list it under "still differs". Never derive a colour by mixing palette colours.
- No file over 800 lines. Split into modules.
- No `unsafe`.
- Behaviour with modes or phases (hover delays, menus, drags, requests) is an explicit state machine: one `enum State` whose variants carry only their own data, and one `fn step(&mut State, Event) -> Effects` (`rune::machine`). Not a cluster of booleans and `Option`s.
- No continuous animation while idle. An idle window draws nothing.
- Long lists use `virtual_rows`.

## Check your work

Only one Rust build may run on this machine at a time (several agents share it). Run every cargo command under the shared lock: `flock /home/bolt/git/rt3c/target/build.lock cargo …`.

```sh
flock /home/bolt/git/rt3c/target/build.lock cargo build -p rt3c
node scripts/guardrails.mjs --base main      # CARD=<ID> for the scope check
target/debug/rt3c --list-scenes
target/debug/rt3c --snap /tmp/out.png --scene <scene> [--size 1280x800]
target/debug/rt3c --tree /tmp/out.json --scene <scene>
target/debug/rt3c --snap /tmp/out.png --scene ui-gallery   # every primitive's story
```

Open the PNG and compare it with upstream. `--tree` lists every element with its role, label and rect.

Pure logic ported from an upstream `.test.ts` (sorting, filtering, formatting) gets the same cases as Rust `#[test]`s in the same file. Views are checked by looking at snapshots, not by tests.

## Rune

Rune is pinned in `Cargo.toml` (the same rev as `anomalyco/opencode-rune`). Its source is at `/home/bolt/git/refs/rune` (at the pinned rev): start from `crates/rune/README.md`, `examples/hello` and `crates/rune-kit/README.md`. `/home/bolt/git/refs/opencode-rune` is a large app built the same way; read it for how it solved something, but don't copy its OpenCode-specific code.
