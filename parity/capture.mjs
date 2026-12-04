#!/usr/bin/env node
// Screenshots upstream T3 web for parity cases: `node parity/capture.mjs <case|all> [--keep]`.
// Starts an isolated, seeded upstream dev stack (lib/upstream.mjs), opens each case in one
// headless Chromium page at 1280x800 with the clock fixed to the fixture's `now`, writes
// parity/out/<case>/web.png (+ web.json: url, crop box), then stops what it started.
// `--keep` leaves the stack up for the next run to reuse (stop it with `--stop`).
// On a shared machine run it under the build lock:
//   flock /home/bolt/git/rt3c/target/build.lock node parity/capture.mjs all
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import os from "node:os";
import { CASES, SIZE, resolveCases } from "./cases.mjs";
import { ROOT, UPSTREAM, ensureStack, fixture, stop } from "./lib/upstream.mjs";

const args = process.argv.slice(2);
const keep = args.includes("--keep");
if (args.includes("--stop")) {
  stop();
  process.exit(0);
}
const names = resolveCases(args.filter((a) => !a.startsWith("--")));

// Upstream's own Playwright. If its pinned browser build isn't downloaded, use the newest
// Chromium already in the Playwright cache rather than downloading one.
const { chromium } = createRequire(path.join(UPSTREAM, "apps/web/package.json"))("playwright");
function executablePath() {
  if (fs.existsSync(chromium.executablePath())) return undefined;
  const cache = path.join(os.homedir(), ".cache/ms-playwright");
  const builds = fs.existsSync(cache) ? fs.readdirSync(cache) : [];
  for (const [prefix, bin] of [
    ["chromium_headless_shell-", "chrome-headless-shell-linux64/chrome-headless-shell"],
    ["chromium-", "chrome-linux64/chrome"],
  ]) {
    const found = builds
      .filter((b) => b.startsWith(prefix))
      .sort((a, b) => Number(b.slice(prefix.length)) - Number(a.slice(prefix.length)))
      .map((b) => path.join(cache, b, bin))
      .find((p) => fs.existsSync(p));
    if (found) return found;
  }
  throw new Error("no Playwright Chromium found; run `npx playwright install chromium` in the upstream checkout");
}

const { stack, started } = await ensureStack();
let browser;
try {
  browser = await chromium.launch({ executablePath: executablePath() });
  for (const name of names) {
    const c = CASES[name];
    const context = await browser.newContext({
      viewport: SIZE,
      deviceScaleFactor: 1,
      colorScheme: c.theme,
      reducedMotion: "reduce",
      locale: "en-US",
      timezoneId: "UTC",
    });
    await context.clock.setFixedTime(new Date(fixture.now));
    // The page's clock is pinned to the fixture's `now`; the server's runs on real time. Work
    // timers (Working 2m) read the server's clock from `serverTime` in its config and probe
    // replies (client-runtime clock.ts), which would add the year or more between the two. The
    // field is optional (older servers omit it), so drop it: the page then times work on its own
    // clock, as it does for such a server.
    await context.routeWebSocket(/.*/, (ws) => {
      const server = ws.connectToServer();
      ws.onMessage((m) => server.send(m));
      server.onMessage((m) => ws.send(typeof m === "string" ? withoutServerTime(m) : m));
    });
    // The sidebar warns when the machine is under load, which says more about whatever else the
    // capturing machine runs than about the app. Hide it the way its own "hide" button does.
    await context.addInitScript(
      ([environmentId, until]) => {
        const kinds = ["memory", "disk", "cpu", "io"];
        localStorage.setItem(
          "t3code:host-pressure-dismissals",
          JSON.stringify(kinds.map((kind) => ({ environmentId, kind, since: null, until }))),
        );
      },
      [stack.environmentId, Date.parse(fixture.now) + 365 * 24 * 3600_000],
    );
    const signIn = await context.request.post(`${stack.origin}/api/auth/browser-session`, {
      data: { credential: stack.credential },
    });
    if (!signIn.ok()) throw new Error(`sign-in failed: ${signIn.status()}`);
    const page = await context.newPage();
    const target = c.thread ? `/${stack.environmentId}/${stack.threads[c.thread]}` : "/";
    await page.goto(stack.origin + target, { waitUntil: "load", timeout: 180_000 });
    await settle(page, c);
    const out = path.join(ROOT, "parity/out", name);
    fs.mkdirSync(out, { recursive: true });
    let clip;
    if (c.crop) {
      const box = await page.locator(c.crop).first().boundingBox({ timeout: 30_000 });
      if (!box) throw new Error(`${name}: ${c.crop} has no box`);
      clip = box;
    }
    await page.screenshot({ path: path.join(out, "web.png"), clip, animations: "disabled", caret: "hide" });
    fs.writeFileSync(
      path.join(out, "web.json"),
      JSON.stringify({ case: name, url: target, theme: c.theme, clip: clip ?? null }, null, 2),
    );
    console.log(`${name}: parity/out/${name}/web.png`);
    await context.close();
  }
} finally {
  await browser?.close();
  if (started && !keep) stop(stack);
}

/** A JSON frame without its `serverTime` fields. */
function withoutServerTime(frame) {
  if (!frame.includes('"serverTime"')) return frame;
  return frame.replace(/,"serverTime":"[^"]*"/g, "").replace(/"serverTime":"[^"]*",?/g, "");
}

/** Waits until the page has drawn the case's content and stopped changing. */
async function settle(page, c) {
  if (c.thread) {
    const title = fixture.threads.find((t) => t.id === c.thread).title;
    await page.getByText(title).first().waitFor({ timeout: 120_000 });
  }
  await page.evaluate(() => document.fonts.ready);
  await page.waitForLoadState("networkidle", { timeout: 30_000 }).catch(() => {});
  // Two equal frames a beat apart: nothing still loading or animating.
  let last = null;
  for (let i = 0; i < 20; i++) {
    await page.waitForTimeout(500);
    const shot = await page.screenshot({ animations: "disabled", caret: "hide" });
    if (last && shot.equals(last)) return;
    last = shot;
  }
}
