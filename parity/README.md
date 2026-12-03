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
started. The first run seeds the home (five replayed turns, a few minutes) and caches it, so later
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
provider playing each turn. Then, with the server stopped, the projection rows (what clients read)
are edited: each thread's timestamps are moved so its last activity is `minsAgo` before `now`, and
the replayed reply is swapped for the fixture's text. The event log is left alone.

Known gaps:

- **Thread status.** Every replayed turn finishes, so web threads read Done (or ready) where the
  fixture has Working, Input or Failed. Sections do match: the seeding turns off upstream's 7-day
  auto-settle (its clock is far past the fixture's `now`) and writes each thread's pin, snooze or
  settle from the `section` field in `fixture.json`.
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
