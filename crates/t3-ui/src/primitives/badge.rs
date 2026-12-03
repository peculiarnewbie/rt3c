//! Ported from upstream `apps/web/src/components/ui/badge.tsx` (T3 Code 23edd5bf83).
//!
//! A small, non-interactive label chip: `inline-flex items-center justify-center gap-1
//! whitespace-nowrap rounded-sm border border-transparent font-medium`. The desktop web app always
//! sits above Tailwind's `sm:` breakpoint, so this uses the default size's `sm:` metrics:
//! `h-4.5 min-w-4.5 px-[calc(--spacing(1)-1px)] text-xs`.

use crate::{Palette, type_scale};
use rune::{Color, El, el, row, text};

/// The `badgeVariants` variants ported so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeVariant {
    Default,
    Secondary,
    Outline,
    Destructive,
}

/// A badge rendering `label` in `variant`, matching web `Badge size="default"`.
pub fn badge(p: &Palette, label: impl Into<String>, variant: BadgeVariant) -> El {
    // `outline` is `bg-background dark:bg-input/32`. The dark palette stores `--input` as a
    // translucent white overlay (`--alpha(white / 11%)`); light's is opaque zinc-300. CSS's `/32`
    // multiplies that alpha, so keep 11% × 32% rather than replacing it.
    let outline_fill = if p.input.a < 1.0 {
        p.input.alpha(p.input.a * 0.32)
    } else {
        p.bg
    };
    let (fill, fg, border) = match variant {
        BadgeVariant::Default => (p.primary, p.primary_fg, Color::TRANSPARENT),
        BadgeVariant::Secondary => (p.muted, p.fg, Color::TRANSPARENT),
        BadgeVariant::Outline => (outline_fill, p.fg, p.input),
        BadgeVariant::Destructive => (p.destructive, p.primary_fg, Color::TRANSPARENT),
    };
    let label = label.into();
    el().h(18.0)
        .min_w(18.0)
        .px(3.0)
        .gap(4.0)
        .center()
        .radius(4.0)
        .fill(fill)
        .border(1.0, border)
        // The web badge has `border border-transparent`: the ring takes layout space even when
        // it draws nothing, so padding sits inside a 1 px edge in every variant.
        .border_layout()
        .child(text(label).font(type_scale::XS_MEDIUM).color(fg))
}

/// Every variant side by side, with the labels from upstream's badge examples.
pub fn story(p: &Palette) -> El {
    row()
        .gap(8.0)
        .center_y()
        .child(badge(p, "Badge", BadgeVariant::Default))
        .child(badge(p, "Secondary", BadgeVariant::Secondary))
        .child(badge(p, "Outline", BadgeVariant::Outline))
        .child(badge(p, "Destructive", BadgeVariant::Destructive))
}
