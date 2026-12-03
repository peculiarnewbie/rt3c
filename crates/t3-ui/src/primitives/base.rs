//! Shared basics (button, list row, separator) the other primitives build on.
//! caller finishes with `.key(..)` and a handler.

use crate::{Palette, type_scale};
use rune::{Color, El, Shadow, el, text};

/// `components/ui/button.tsx` variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Default,
    Secondary,
    Ghost,
    Outline,
    Destructive,
}

/// A labelled button like the web `Button` at its default size on a desktop-width window
/// (`sm:h-8`, `px-[calc(--spacing(3)-1px)]` inside a 1 px border, `rounded-[--control-radius]`
/// (8 px), `font-medium sm:text-sm`). Filled variants have a border of their fill and the
/// `inset-shadow-[0_1px_white/16%]` top highlight, flattened onto the fill.
pub fn button(p: &Palette, label: impl Into<String>, variant: ButtonVariant) -> El {
    let (fill, fg, solid) = match variant {
        ButtonVariant::Default => (p.primary, p.primary_fg, true),
        ButtonVariant::Secondary => (p.secondary, p.secondary_fg, false),
        ButtonVariant::Ghost => (Color::TRANSPARENT, p.fg, false),
        // `outline`: `border-input bg-popover`, dark `bg-input/32`, `text-foreground`.
        ButtonVariant::Outline => (if p.dark { p.input_32 } else { p.popover }, p.fg, false),
        ButtonVariant::Destructive => (p.destructive, Color::WHITE, true),
    };
    let label = label.into();
    let mut b = el()
        .role("button")
        .label(label.clone())
        .focusable(true)
        .h(32.0)
        .px(12.0)
        .center()
        .radius(8.0)
        .fill(fill)
        .border(
            1.0,
            match variant {
                ButtonVariant::Default | ButtonVariant::Destructive => fill,
                ButtonVariant::Outline => p.input,
                ButtonVariant::Secondary | ButtonVariant::Ghost => Color::TRANSPARENT,
            },
        )
        .child(text(label).font(type_scale::SM_MEDIUM).color(fg));
    if solid {
        b = b.box_shadow(Shadow {
            y: 1.0,
            color: p.control_highlight,
            inset: true,
            ..Shadow::default()
        });
    } else if variant == ButtonVariant::Outline {
        // `shadow-xs/5` and the inner top hairline (`0 1px black/4%`, dark `0 -1px white/6%`).
        b = b
            .shadow(1.0, 2.0, p.shadow_xs)
            .box_shadow(Shadow {
                y: if p.dark { -1.0 } else { 1.0 },
                color: p.control_edge,
                inset: true,
                ..Shadow::default()
            });
    }
    b
}

/// A row in a list (sidebar thread row, menu item): full width, `h-8`, `rounded-md`. `selected`
/// is the open item, which the web sidebar fills with `--sidebar-row-active` and, in light,
/// rings with `ring-sidebar-border/70`.
pub fn list_row(p: &Palette, selected: bool) -> El {
    let row = el()
        .role("button")
        .focusable(true)
        .w_full()
        .h(32.0)
        .px(8.0)
        .center_y()
        .gap(8.0)
        .radius(6.0);
    if selected {
        row.fill(p.sidebar_row_active).border(1.0, p.sidebar_row_ring)
    } else {
        row.fill(Color::TRANSPARENT)
    }
}

/// A 1 px divider.
pub fn separator(p: &Palette) -> El {
    el().w_full().h(1.0).fill(p.border)
}

/// The button's variants side by side, for the `ui-gallery` scene.
pub fn story(p: &Palette) -> El {
    [
        ("Button", ButtonVariant::Default),
        ("Secondary", ButtonVariant::Secondary),
        ("Ghost", ButtonVariant::Ghost),
        ("Outline", ButtonVariant::Outline),
        ("Delete", ButtonVariant::Destructive),
    ]
    .into_iter()
    .fold(rune::row().gap(8.0).center_y(), |r, (label, v)| {
        r.child(button(p, label, v))
    })
}
