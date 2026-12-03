//! Ported from upstream `apps/web/src/components/ui/empty.tsx` (T3 Code 23edd5bf83).
//!
//! An empty state: a column centred in its parent with an optional media mark, a header (title
//! and description) and a content slot for actions, as upstream composes `Empty`, `EmptyMedia`,
//! `EmptyHeader`, `EmptyTitle`, `EmptyDescription` and `EmptyContent`.
//!
//! Upstream's `size` changes the padding, the gap, the title/description type and the media's
//! bottom margin. `EmptyMedia variant="icon"` fans two rotated cards behind a 36 pt bordered card
//! that holds the icon; the default variant draws the media as it is.
//!
//! ```
//! use t3_ui::palette;
//! use t3_ui::primitives::empty::{
//!     EmptySize, empty, empty_description, empty_header, empty_title,
//! };
//!
//! let p = palette(true);
//! let state = empty(EmptySize::Default)
//!     .child(
//!         empty_header()
//!             .child(empty_title(&p, EmptySize::Default, "Pick a thread to continue"))
//!             .child(empty_description(
//!                 &p,
//!                 EmptySize::Default,
//!                 "Select an existing thread or create a new one to get started.",
//!             )),
//!     );
//! # let _ = state;
//! ```
//!
//! Every size rounds to the desktop breakpoint (`md:`), since the web app's window is wider than
//! 768 px. `text-balance` has no Rune equivalent, so descriptions wrap greedily.

use super::base::{ButtonVariant, button};
use crate::palette::over;
use crate::Palette;
use rune::{Align, Color, El, Icon, Shadow, col, el, icon, row, text};

/// `Empty`'s size variants: the desktop (`md:`) values of `emptySizeClassName`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EmptySize {
    /// `min-h-64 gap-4 p-6 md:p-10`, with the smaller title and description type.
    Compact,
    /// `gap-6 p-6 md:p-12`.
    #[default]
    Default,
    /// `gap-6 p-6 md:p-12 [&_[data-slot=empty-title]]:text-2xl sm:text-3xl`.
    Hero,
}

impl EmptySize {
    /// `p-6 md:p-12`; compact's `md:p-10`.
    fn padding(self) -> f32 {
        match self {
            EmptySize::Compact => 40.0,
            EmptySize::Default | EmptySize::Hero => 48.0,
        }
    }

    /// `gap-6`; compact's `gap-4`.
    fn gap(self) -> f32 {
        match self {
            EmptySize::Compact => 16.0,
            EmptySize::Default | EmptySize::Hero => 24.0,
        }
    }

    /// `EmptyMedia`'s `mb-6`, which compact resets to `mb-0`.
    fn media_gap(self) -> f32 {
        match self {
            EmptySize::Compact => 0.0,
            EmptySize::Default | EmptySize::Hero => 24.0,
        }
    }
}

/// `EmptyMedia`'s `variant`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EmptyMediaVariant {
    /// `bg-transparent`: the media draws at its own size.
    #[default]
    Default,
    /// A 36 pt `rounded-md border bg-card` tile with two fanned cards behind it, and the icon at
    /// 18 pt.
    Icon,
}

/// The `Empty` container: `flex min-w-0 flex-1 flex-col items-center justify-center text-balance
/// text-center` plus the size's padding and gap. Add media, a header and content as children.
pub fn empty(size: EmptySize) -> El {
    let mut root = col()
        .grow(1.0)
        .min_w(0.0)
        .items_center()
        .justify_center()
        .gap(size.gap())
        .padding(size.padding());
    if size == EmptySize::Compact {
        // `min-h-64`.
        root = root.min_h(256.0);
    }
    root
}

/// `EmptyHeader`: `flex max-w-sm flex-col items-center text-center`.
pub fn empty_header() -> El {
    col().max_w(384.0).items_center()
}

/// `EmptyMedia`: `relative mb-6` (compact `mb-0`) around the media. For
/// [`EmptyMediaVariant::Icon`], pass an 18 pt icon tinted the way upstream's `text-foreground`
/// tints it (usually `p.fg`); an explicit palette colour on the icon wins, as a
/// `text-muted-foreground` class on the upstream icon does.
pub fn empty_media(p: &Palette, size: EmptySize, variant: EmptyMediaVariant, media: El) -> El {
    let wrapper = el().center().mb(size.media_gap());
    match variant {
        EmptyMediaVariant::Default => wrapper.child(media),
        EmptyMediaVariant::Icon => wrapper
            .w(36.0)
            .h(36.0)
            .child(media_ghost(p, true))
            .child(media_ghost(p, false))
            .child(media_card(p).child(media)),
    }
}

/// `EmptyTitle`: `font-semibold`, centred and wrapped at the header's `max-w-sm`.
pub fn empty_title(p: &Palette, size: EmptySize, title: impl Into<String>) -> El {
    text(title.into())
        .font(title_style(size))
        .color(p.fg)
        .align(Align::Center)
        .wrap()
        .max_w(384.0)
}

/// `EmptyDescription`: `text-muted-foreground`, centred and wrapped at the header's `max-w-sm`.
/// The 4 pt top margin is upstream's `[[data-slot=empty-title]+&]:mt-1` (and its description
/// sibling rule). Upstream underlines links inside it; this takes plain text, so it has no
/// inline links yet.
pub fn empty_description(p: &Palette, size: EmptySize, description: impl Into<String>) -> El {
    text(description.into())
        .font(description_style(size))
        .color(p.muted_fg)
        .align(Align::Center)
        .wrap()
        .max_w(384.0)
        .mt(4.0)
}

/// `EmptyContent`: `flex w-full min-w-0 max-w-sm flex-col items-center gap-4 text-balance
/// text-sm`; the action slot. Add buttons or a row of them.
pub fn empty_content() -> El {
    col().w_full().min_w(0.0).max_w(384.0).items_center().gap(16.0)
}

// TODO(t3-ui): `text-xl` (20 pt/28 pt, 600), compact's `text-[1.0625rem]` (17 pt/24 pt),
// hero's `text-2xl sm:text-3xl` (30 pt/36 pt at desktop), and descriptions' `text-sm` (14 pt/20
// pt) and compact's `text-[0.8125rem] leading-[1.125rem]` (13 pt/18 pt) have no `type_scale`
// entries yet; these mirror the upstream metrics until they do.
fn title_style(size: EmptySize) -> rune::TextStyle {
    match size {
        EmptySize::Compact => rune::TextStyle::new(17.0, 600.0).lh(24.0),
        EmptySize::Default => rune::TextStyle::new(20.0, 600.0).lh(28.0),
        EmptySize::Hero => rune::TextStyle::new(30.0, 600.0).lh(36.0),
    }
}

fn description_style(size: EmptySize) -> rune::TextStyle {
    match size {
        EmptySize::Compact => rune::TextStyle::new(13.0, 400.0).lh(18.0),
        EmptySize::Default | EmptySize::Hero => rune::TextStyle::new(14.0, 400.0).lh(20.0),
    }
}

/// The front card of `EmptyMedia variant="icon"`: `size-9 rounded-md border bg-card
/// text-foreground shadow-sm/5`.
fn media_card(p: &Palette) -> El {
    // `shadow-sm/5` is Tailwind's two-layer `sm` shadow at 5% black. TODO(t3-ui): a flattened
    // shadow token; flattening it onto `bg` follows palette.rs.
    let drop = over(p.bg, Color::BLACK, 0.05);
    card(p)
        .box_shadow(Shadow {
            y: 1.0,
            blur: 3.0,
            color: drop,
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            y: 1.0,
            blur: 2.0,
            spread: -1.0,
            color: drop,
            ..Shadow::default()
        })
}

/// One of the two `aria-hidden` cards behind the front one: `-rotate-10`/`rotate-10`,
/// `scale-84`, translated 2 pt outward, anchored to its bottom corner, with no shadow.
fn media_ghost(p: &Palette, left: bool) -> El {
    let mut ghost = card(p).origin(if left { 0.0 } else { 1.0 }, 1.0);
    ghost = if left {
        ghost
            .rotate(-10f32.to_radians())
            .offset(-2.0, 0.0)
            .pin(Some(0.0), None, None, Some(1.0))
    } else {
        ghost
            .rotate(10f32.to_radians())
            .offset(2.0, 0.0)
            .pin(None, None, Some(0.0), Some(1.0))
    };
    ghost.scale(0.84).a11y_hidden()
}

/// The 36 pt `rounded-md border bg-card` box the icon sits in, with the `before:` inner edge the
/// variant gives all three cards: `shadow-[0_1px_--color-black/4%]` in light and
/// `dark:shadow-[0_-1px_--color-white/6%]` in dark. TODO(t3-ui): the inner edge tints
/// (`--color-black/4%`, `--color-white/6%`) have no palette token.
fn card(p: &Palette) -> El {
    // TODO(t3-ui): a `--border` flattened over card surfaces. `p.border` is flattened onto the
    // page background; on a card, dark's white/8% border composites over the card fill instead.
    let border = if is_dark(p) {
        over(p.card, Color::WHITE, 0.08)
    } else {
        p.border
    };
    el().size(36.0, 36.0)
        .center()
        .radius(6.0)
        .fill(p.card)
        .border(1.0, border)
        .box_shadow(if is_dark(p) {
            Shadow {
                y: 1.0,
                color: over(p.card, Color::WHITE, 0.06),
                inset: true,
                ..Shadow::default()
            }
        } else {
            Shadow {
                y: -1.0,
                color: over(p.card, Color::BLACK, 0.04),
                inset: true,
                ..Shadow::default()
            }
        })
}

/// Whether the palette is the dark theme, read from the card surface both themes define.
fn is_dark(p: &Palette) -> bool {
    p.card.luminance() < 0.5
}

/// Every size and media variant: compact with the icon card, default with plain media and an
/// action, and hero with two actions.
pub fn story(p: &Palette) -> El {
    let phone = icon(&SMARTPHONE, 18.0).color(p.fg);
    let message = icon(&MESSAGE_SQUARE, 24.0).color(p.fg);

    col()
        .w_full()
        .gap(8.0)
        .child(example(
            256.0,
            empty(EmptySize::Compact)
                .child(empty_media(
                    p,
                    EmptySize::Compact,
                    EmptyMediaVariant::Icon,
                    phone,
                ))
                .child(
                    empty_header()
                        .child(empty_title(p, EmptySize::Compact, "No mobile clients"))
                        .child(empty_description(
                            p,
                            EmptySize::Compact,
                            "Install T3 Code on your phone and sign in to T3 Connect to get push \
                             notifications and Live Activities.",
                        )),
                ),
        ))
        .child(example(
            296.0,
            empty(EmptySize::Default)
                .child(empty_media(
                    p,
                    EmptySize::Default,
                    EmptyMediaVariant::Default,
                    message,
                ))
                .child(
                    empty_header()
                        .child(empty_title(p, EmptySize::Default, "No computer connected"))
                        .child(empty_description(
                            p,
                            EmptySize::Default,
                            "Your agents run on your computer. Start T3 Code there first.",
                        )),
                )
                .child(
                    empty_content().child(button(p, "Open Environments", ButtonVariant::Default)),
                ),
        ))
        .child(example(
            220.0,
            empty(EmptySize::Hero)
                .child(
                    empty_header()
                        .child(empty_title(p, EmptySize::Hero, "What should we work on?"))
                        .child(empty_description(
                            p,
                            EmptySize::Hero,
                            "Add a project, or start without one.",
                        )),
                )
                .child(
                    empty_content().child(
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(button(p, "Add project", ButtonVariant::Default))
                            .child(button(
                                p,
                                "Start without a project",
                                ButtonVariant::Secondary,
                            )),
                    ),
                ),
        ))
}

/// A fixed-height stage so each `Empty`'s `flex-1` has a bounded parent in the gallery.
fn example(height: f32, state: El) -> El {
    col().w_full().h(height).child(state)
}

/// Lucide `smartphone`, the mobile clients empty state's media.
static SMARTPHONE: Icon = Icon {
    name: "empty-smartphone",
    view: 24.0,
    body: r#"<rect width="14" height="20" x="5" y="2" rx="2" ry="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M12 18h.01" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

/// Lucide `message-square`, a plain (unboxed) media example.
static MESSAGE_SQUARE: Icon = Icon {
    name: "empty-message-square",
    view: 24.0,
    body: r#"<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
