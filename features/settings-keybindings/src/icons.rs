//! The two glyphs the Keybindings toolbar uses, copied from `lucide-react` 0.564.0 (ISC).
//! Upstream: `apps/web/src/components/settings/KeybindingsSettings.tsx` (`PlusIcon`,
//! `FileJsonIcon`) at `UPSTREAM`.

use rune::Icon;

/// Lucide `plus`.
pub static PLUS: Icon = Icon {
    name: "plus",
    view: 24.0,
    body: "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M5 12h14\"/><path d=\"M12 5v14\"/></svg>",
};

/// Lucide `file-json`, which lucide draws as `file-braces`.
pub static FILE_JSON: Icon = Icon {
    name: "file-json",
    view: 24.0,
    body: "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z\"/><path d=\"M14 2v5a1 1 0 0 0 1 1h5\"/><path d=\"M10 12a1 1 0 0 0-1 1v1a1 1 0 0 1-1 1 1 1 0 0 1 1 1v1a1 1 0 0 0 1 1\"/><path d=\"M14 18a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1 1 1 0 0 1-1-1v-1a1 1 0 0 0-1-1\"/></svg>",
};
