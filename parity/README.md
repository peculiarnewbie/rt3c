# Parity captures

Screenshots of upstream T3 web (at `UPSTREAM`) and rt3c showing the same fixture, side by side,
with a pixel diff.

## Run a case (reviewer)

```sh
flock /home/bolt/git/rt3c/target/build.lock node parity/capture.mjs all   # web.png per case
flock /home/bolt/git/rt3c/target/build.lock cargo build -p rt3c
node parity/diff.mjs all                                                   # rune.png, diff.png
```

Each case writes `parity/out/<case>/{web,rune,diff}.png` and `result.json`; `parity/out/summary.md`
has the table. In `diff.png`, magenta is a strong difference (a channel off by more than 48),
amber a mild one (more than 14), grey is the same. Open `web.png` and `rune.png` too: the % only
says how much differs, not why.

`capture.mjs` starts its own upstream dev stack (server + Vite) in a fresh temp home
(`$TMPDIR/rt3c-parity-<uid>/home`, never `~/.t3`), signs a headless Chromium in, opens each case
at 1280x800 with the clock fixed to the fixture's `now`, screenshots it, and stops everything it
started. The first run seeds the home (a replayed turn per thread, a few minutes) and caches it, so later
runs only start the stack. `--keep` leaves the stack up for the next run to reuse;
`--stop` stops it. Run captures under the build lock above: the stack and Chromium need a lot of
memory.

Needs the upstream checkout at `/home/bolt/git/refs/t3code-upstream` (or `T3_UPSTREAM`) with its
deps installed. It uses upstream's Playwright, and the newest Chromium in `~/.cache/ms-playwright`
if Playwright's own build isn't downloaded.

## Add a case (card author)

Add an entry to `CASES` in `cases.mjs`: the fixture thread to open (or `null` for the home
screen), the rt3c scene showing the same state (`null` is the start state), and optionally
`crop`, a CSS selector on the web page whose box both images are cut to. `pair(name, …)` makes a
dark case and its `-light` twin. Then `node parity/capture.mjs <name>` and
`node parity/diff.mjs <name>`.

The seeded data is `fixture.json`, which mirrors `t3_kernel::fixture::sample_model()` (a test in
`fixture.rs` keeps them in step). Changing it re-seeds on the next capture.

## How the web app is seeded, and where it can't match

Projects are added and threads started through upstream's own CLI, with the free `Replay (dev)`
provider playing each turn (`lib/seed.mjs`). Then, with the server stopped, the projection rows
(what clients read) are edited: each thread's timestamps are moved so its last activity is
`minsAgo` before `now`, the replayed reply is swapped for the fixture's text, and its last visit
(`unseen`), pin, snooze or settle (`section`) is written. The event log is left alone. The seeding
turns off upstream's 7-day auto-settle, since its clock is far past the fixture's `now`.

Each thread's `status` comes from how its turn really ends. While seeding, devReplay starts its
agent through `lib/replay-proxy.mjs`, which passes everything through to upstream's replay agent
but can change how a turn ends:

| `status` | Turn | What the server holds | Sidebar |
| --- | --- | --- | --- |
| `idle` | plays as recorded | a completed run | Done if `unseen`, else nothing |
| `failed` | the prompt is answered with an error | a failed run and its error item | Failed (`unseen`) |
| `needs-input` | the `question` replay asks the user | a running run, a pending `user_input` request | Input |
| `running` | plays, but its end is withheld | a running run | Working |

A server that stops or starts ends every turn still in flight (`ProviderRuntimeRecoveryService`
terminalizes runs and closes open requests), so the last two can't survive into the cached home
as they are. Their rows are snapshotted while the seeding server holds them, rewritten like the
rest, and written back on the capture server right after its startup recovery logs
`V2 orchestration recovery completed`, before any client connects; the rig then checks the server
left them alone. Nothing but a client acts on those turns afterwards.

The capture page's clock is pinned to `now`, while the server's runs on real time. Upstream times
work (`Working 2m`) on the server's clock, learnt from `serverTime` in its config and probe
replies; `capture.mjs` drops that optional field from the server's frames, so the page times work
on its own clock as it does for a server that doesn't report one.

Known gaps:

- **Provider.** Every thread runs on `Replay (dev)`: the web rows show its icon and the composer
  says "Multi turn" where the fixture has Codex, Claude and their models.
- **Answering live threads.** The restored Working and Input threads have no agent behind them:
  stopping, answering or sending to them on the capture server fails. Captures only look.
- **Who wrote the first message.** Threads started from the CLI count as agent-started, so the
  web shows the user's message as a collapsed "Agent" chip rather than a user bubble.
- **Branch and path.** Threads run in the project folder on `main`, not on the fixture's
  `t3/<id>` branches; projects live in the temp home, not `~/code/<name>`.
- **Machine-dependent chrome.** The environment label comes from the fixture. The sidebar's load warning
  is hidden through its own dismissal setting, since it reports on the capturing machine.
- **Never pixel-equal.** The sidebar's grain texture and the dev build's banner art behind
  "T3 Code" are noise to the diff; the thread details card on the right is upstream's default
  and stays in the capture.
- **Mono font.** rt3c bundles Liberation Mono, which is what the web's `--font-mono` stack
  resolves to in Chromium on Linux; on macOS the web app shows SF Mono instead.

## Checking a colour

`crates/t3-ui/src/palette.rs` flattens every translucent CSS colour onto its surface as
Chromium paints it (Rune blends in linear light, browsers in sRGB). To check one, draw the CSS
expression as a swatch in headless Chromium, read the pixel, and add it to the `matches_chromium`
test there.
