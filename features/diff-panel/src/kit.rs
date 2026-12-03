//! rune-kit's diff view reads semantic tokens; T3 Code has its own palette. This derives a
//! `Kit` from `t3_ui::palette` so the diff's code surface, text, borders and counter tints match
//! the rest of the window. Upstream: `apps/web/src/index.css`'s diff tokens and
//! `apps/web/src/components/diffs/StyledDiffCodeView.tsx`.
//!
//! TODO(t3-ui): `--diff-addition` / `--diff-addition-foreground` (emerald-500 / emerald-400)
//! have no token in `Palette`, so added lines, the file-state icon and `+N` counts use
//! `--foreground`. Deletions use `--destructive`, which is upstream's red family.

use rune_kit::{Kit, Palette as KitPalette, StateColors};
use t3_ui::palette;

pub fn kit(s: &t3_kernel::AppState) -> Kit {
    let p = palette(s.dark);
    let mut k = Kit::neutral(s.dark);
    k.blend_over = Some(p.bg);
    k.c = KitPalette {
        bg_base: p.bg,
        // The panel's file headers and code share upstream's `--code-background`, which the
        // diff surface overrides to `--background`.
        layer_01: p.bg,
        text_base: p.fg,
        text_muted: p.muted_fg,
        text_faint: p.muted_fg,
        text_accent: p.primary,
        border_weak: p.bg,
        border_base: p.border,
        border_focus: p.primary,
        info: StateColors {
            bg: p.muted,
            fg: p.primary,
            border: p.border,
            icon: p.primary,
        },
        success: StateColors {
            bg: p.muted,
            fg: p.fg,
            border: p.border,
            icon: p.fg,
        },
        danger: StateColors {
            bg: p.muted,
            fg: p.destructive,
            border: p.border,
            icon: p.destructive,
        },
        ..k.c
    };
    k
}
