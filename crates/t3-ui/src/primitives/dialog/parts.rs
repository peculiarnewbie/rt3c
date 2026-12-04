//! The pieces inside a dialog: header, title, description, panel, footer and actions.
//! Upstream `dialog.tsx` / `alert-dialog.tsx`.

use super::{GAP, Kind, PAD, RADIUS};
use crate::palette::over;
use crate::primitives::{ButtonVariant, button};
use crate::{Palette, type_scale};
use rune::{El, Icon, ScrollSpec, col, el, icon, row, text};

/// `DialogFooter` / `AlertDialogFooter`'s `variant`.
pub use super::options::FooterVariant;
/// Which piece of the dialog CSS `:has()` rules apply.
pub use super::options::PanelSpacing;

/// The white-on-black `X` from lucide-react, which upstream's close button draws.
static CLOSE_ICON: Icon = Icon {
    name: "dialog-close",
    view: 24.0,
    body: r#"<path d="M18 6 6 18M6 6l12 12" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// `DialogHeader`: `flex flex-col gap-2 p-6`, with `pb-3` when a [`panel`] follows.
pub fn header(key: impl Into<String>, above_panel: bool) -> El {
    let header = col().key(key).gap(GAP).padding(PAD);
    if above_panel { header.pb(12.0) } else { header }
}

/// `AlertDialogHeader`: the same box at desktop widths (`sm:text-left`), with
/// `min-h-0` so a tall description can scroll.
pub fn alert_header(key: impl Into<String>) -> El {
    col().key(key).gap(GAP).padding(PAD).min_h(0.0)
}

/// `DialogTitle` / `AlertDialogTitle`: `wrap-anywhere font-semibold text-xl`.
pub fn title(p: &Palette, label: impl Into<String>) -> El {
    text(label)
        .font(type_scale::XL_SEMIBOLD)
        .color(p.fg)
        .wrap_anywhere()
}

/// `DialogDescription`: `text-muted-foreground text-sm`.
pub fn description(p: &Palette, label: impl Into<String>) -> El {
    text(label)
        .font(type_scale::SM)
        .color(p.muted_fg)
        .wrap_anywhere()
}

/// `AlertDialogDescription`: muted `text-sm` that wraps anywhere and scrolls once it
/// passes `min(24rem, 60dvh)`.
pub fn alert_description(key: impl Into<String>, p: &Palette, label: impl Into<String>) -> El {
    col()
        .key(key)
        .max_h(384.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(
            text(label)
                .font(type_scale::SM)
                .color(p.muted_fg)
                .wrap_anywhere()
                .selectable(true),
        )
}

/// `DialogPanel`: the body between header and footer, scrolled when it outgrows the
/// popup. Its `space-y-4 p-6` content is padded per [`PanelSpacing`]'s `:has()` rules.
pub fn panel(
    key: impl Into<String>,
    spacing: PanelSpacing,
    children: impl IntoIterator<Item = El>,
) -> El {
    let mut inner = col().padding(PAD).gap(16.0);
    if spacing.below_header {
        inner = inner.pt(4.0);
    }
    if spacing.above_bare_footer {
        inner = inner.pb(4.0);
    }
    let inner = children_into(inner, children);
    col()
        .key(key)
        .min_h(0.0)
        .shrink()
        .scroll(ScrollSpec::default())
        // `ScrollArea scrollFade`: a 1.5 rem fade on whichever edge has content under it.
        .scroll_edge_fade(24.0)
        .child(inner)
}

/// `DialogFooter`: a right-aligned row, `gap-2 px-6`, `py-4`; by default with a top
/// border and `bg-muted/72`, and bottom corners one pixel inside the popup's radius.
pub fn footer(
    key: impl Into<String>,
    p: &Palette,
    variant: FooterVariant,
    children: impl IntoIterator<Item = El>,
) -> El {
    footer_for(key, p, variant, Kind::Dialog, children)
}

/// `AlertDialogFooter`: like [`footer`], but the bare variant is `pb-6` with no top
/// padding (`DialogFooter`'s bare is `py-4`).
pub fn alert_footer(
    key: impl Into<String>,
    p: &Palette,
    variant: FooterVariant,
    children: impl IntoIterator<Item = El>,
) -> El {
    footer_for(key, p, variant, Kind::Alert, children)
}

fn footer_for(
    key: impl Into<String>,
    p: &Palette,
    variant: FooterVariant,
    kind: Kind,
    children: impl IntoIterator<Item = El>,
) -> El {
    let mut footer = row()
        .key(key)
        .w_full()
        .px(PAD)
        .gap(GAP)
        .flex_wrap()
        .justify_end()
        .items_center()
        .corners([0.0, 0.0, RADIUS - 1.0, RADIUS - 1.0]);
    footer = match (variant, kind) {
        (FooterVariant::Default, _) => footer
            .py(16.0)
            .fill(over(p.bg, p.muted, 0.72))
            .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
            .border_layout(),
        (FooterVariant::Bare, Kind::Alert) => footer.pb(24.0),
        (FooterVariant::Bare, Kind::Dialog) => footer.py(16.0),
    };
    children_into(footer, children)
}

/// `DialogAction` / `AlertDialogAction`: a [`Button`](super::super::button) that a fresh
/// modal focuses first, like Base UI's `[data-slot="dialog-action"]` initial focus.
/// Build Cancel (or a destructive confirm, which upstream's type excludes from
/// `DialogAction`) with [`button`] instead.
pub fn action(p: &Palette, label: impl Into<String>, variant: ButtonVariant) -> El {
    button(p, label, variant).autofocus()
}

/// The corner close control: ghost `Button size="icon"`, `absolute end-2 top-2`, X
/// icon 16 px in the muted colour, `aria-label="Close"`.
pub fn close_button(p: &Palette, key: impl Into<String>) -> El {
    el().key(key)
        .role("button")
        .label("Close")
        .focusable(true)
        .size(32.0, 32.0)
        .center()
        .radius(8.0)
        .hover(p.accent)
        .press(p.accent)
        .child(icon(&CLOSE_ICON, 16.0).color(p.muted_fg))
}

fn children_into(mut parent: El, children: impl IntoIterator<Item = El>) -> El {
    for child in children {
        parent = parent.child(child);
    }
    parent
}
