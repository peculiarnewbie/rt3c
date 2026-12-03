//! Keyboard shortcut chips, from upstream `apps/web/src/components/ui/kbd.tsx` at 23edd5bf83.
//! `Kbd` draws one key (`h-5 min-w-5 px-1 rounded text-xs font-medium` in muted text on
//! `foreground/[0.07]`, or an outline key with a 2 px bottom border); `KbdGroup` lays a chord's
//! keys out 4 px apart.

use crate::{Palette, type_scale};
use rune::{El, row, text};

/// `components/ui/kbd.tsx` `Kbd` variants. `Outline` draws a physical key so the hint stays
/// distinct inside surrounding text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KbdVariant {
    Default,
    Outline,
}

/// One keycap. On the web: `inline-flex h-5 min-w-5 items-center justify-center gap-1 rounded
/// px-1 font-medium font-sans text-muted-foreground text-xs`, filled with `foreground/[0.07]`;
/// `Outline` instead draws `border border-b-2 border-foreground/15 px-1.5`.
pub fn kbd(p: &Palette, label: impl Into<String>, variant: KbdVariant) -> El {
    let label = label.into();
    let mut key = row()
        .w_fit()
        .h(20.0)
        .min_w(20.0)
        .gap(4.0)
        .center()
        .radius(4.0);
    key = match variant {
        KbdVariant::Default => key.px(4.0).fill(p.fg.alpha(0.07)),
        KbdVariant::Outline => key
            .px(6.0)
            .border_sides([1.0, 1.0, 2.0, 1.0], p.fg.alpha(0.15))
            .border_layout(),
    };
    key.child(text(label).font(type_scale::XS_MEDIUM).color(p.muted_fg))
}

/// `KbdGroup`: `inline-flex items-center gap-1`, a chord's keys as separate chips. Pass the
/// labels in reading order (`["⌘", "K"]`, `["Ctrl", "K"]`).
pub fn kbd_group(p: &Palette, keys: &[&str]) -> El {
    keys.iter()
        .fold(row().w_fit().center_y().gap(4.0), |group, key| {
            group.child(kbd(p, *key, KbdVariant::Default))
        })
}

/// Every variant side by side: the ⌘K and Ctrl+K chords from their key lists, single keys, and
/// the outline physical-key hint.
pub fn story(p: &Palette) -> El {
    use rune::col;

    let separator = || text("/").font(type_scale::XS).color(p.muted_fg);
    col()
        .gap(12.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(kbd_group(p, &["⌘", "K"]))
                .child(separator())
                .child(kbd_group(p, &["Ctrl", "K"]))
                .child(kbd(p, "Esc", KbdVariant::Default)),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(kbd(p, "⇥ Tab", KbdVariant::Outline))
                .child(kbd(p, "?", KbdVariant::Outline))
                .child(kbd(p, "↵ Enter", KbdVariant::Default)),
        )
}
