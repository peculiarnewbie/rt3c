// Paired captures: what the web app shows (`web`) next to an rt3c scene (`scene`).
// A case is one theme; `-light` twins use the light theme. `crop` names a web element whose
// box both images are cut to (so the case is that region only); without it the case is the
// whole 1280x800 window.
//
// Adding one: give it a name, the fixture thread to open (an id in parity/fixture.json, or
// null for the home screen), the rt3c scene that shows the same state (`rt3c --list-scenes`; null: the start state),
// and optionally a CSS selector to crop to. Then `node parity/capture.mjs <name>` and
// `node parity/diff.mjs <name>`.

export const SIZE = { width: 1280, height: 800 };

const pair = (name, base) => ({
  [name]: { ...base, theme: "dark" },
  [`${name}-light`]: { ...base, theme: "light", scene: base.lightScene ?? `${base.scene}-light` },
});

export const CASES = {
  // The whole window with the running thread open.
  ...pair("window", { thread: "t-1", scene: null, lightScene: "light" }),
  // Just the sidebar column.
  ...pair("sidebar", {
    thread: "t-1",
    scene: null,
    lightScene: "light",
    crop: '[data-slot="sidebar-container"]',
  }),
};

export function resolveCases(names) {
  if (names.length === 0 || names.includes("all")) return Object.keys(CASES);
  for (const n of names) {
    if (!CASES[n]) {
      throw new Error(`unknown case "${n}"; known: ${Object.keys(CASES).join(", ")}`);
    }
  }
  return names;
}
