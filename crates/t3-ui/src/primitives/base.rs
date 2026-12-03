//! Shared basics (button, list row, separator) the other primitives build on.
//! caller finishes with `.key(..)` and a handler.

use crate::{Palette, type_scale};
use rune::{El, el, text};

/// `components/ui/button.tsx` variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Default,
    Secondary,
    Ghost,
    Destructive,
}

/// A labelled button, `h-8 px-3 rounded-md text-sm font-medium` like the web `Button size="sm"`.
pub fn button(p: &Palette, label: impl Into<String>, variant: ButtonVariant) -> El {
    let (fill, fg) = match variant {
        ButtonVariant::Default => (p.primary, p.primary_fg),
        ButtonVariant::Secondary => (p.accent, p.fg),
        ButtonVariant::Ghost => (rune::Color::TRANSPARENT, p.fg),
        ButtonVariant::Destructive => (p.destructive, p.primary_fg),
    };
    let label = label.into();
    el().role("button")
        .label(label.clone())
        .focusable(true)
        .h(32.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(fill)
        .child(text(label).font(type_scale::SM_MEDIUM).color(fg))
}

/// A row in a list (sidebar thread row, menu item): full width, `h-8`, hover fill.
pub fn list_row(p: &Palette, selected: bool) -> El {
    el().role("button")
        .focusable(true)
        .w_full()
        .h(32.0)
        .px(8.0)
        .center_y()
        .gap(8.0)
        .radius(6.0)
        .fill(if selected {
            p.sidebar_row_selected
        } else {
            rune::Color::TRANSPARENT
        })
}

/// A 1 px divider.
pub fn separator(p: &Palette) -> El {
    el().w_full().h(1.0).fill(p.border)
}
