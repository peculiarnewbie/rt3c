//! Ported from upstream `apps/web/src/components/ui/spinner.tsx` (T3 Code 23edd5bf83).
//!
//! A `lucide-react` `LoaderCircleIcon`: a 270° ring with round caps, two units wide on a 24-unit
//! viewBox, turning once a second (`--animate-spin`: `spin 1s linear infinite`), exposed as a
//! `role="status"` named "Loading". Upstream pauses the CSS animation through
//! `observeVisibleAnimation` while the icon is off screen, the document is hidden, or Reduce
//! Motion is on; Rune's renderer owns loop visibility the same way, so [`LoopSpec::rotation`]
//! only samples while the icon is on screen and holds its first pose under Reduce Motion.
//!
//! `current` is CSS `currentColor`: the ink takes the surrounding text colour on the web, so the
//! primitive defaults it to `--foreground` and callers inside another colour (a primary button's
//! white label) override it with `El::color`.
//!
//! There is no default size upstream: a standalone icon is lucide's 24 units, while a Button's
//! `[&_svg:not([class*='size-'])]:size-4` shrinks an unsized glyph to 16. Callers pass the size
//! they want; `SpinnerSize::Md` (16) matches that common in-button glyph.

use crate::{Palette, type_scale};
use rune::{El, Icon, LoopSpec, col, icon, labels, row, text};

/// `size-3`, `size-3.5`, `size-4` and `size-5`: 12, 14, 16 and 20 CSS px.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpinnerSize {
    Xs,
    Sm,
    Md,
    Lg,
}

impl SpinnerSize {
    pub const fn points(self) -> f32 {
        match self {
            SpinnerSize::Xs => 12.0,
            SpinnerSize::Sm => 14.0,
            SpinnerSize::Md => 16.0,
            SpinnerSize::Lg => 20.0,
        }
    }
}

/// `tone`: `current` inherits the surrounding text colour (`--foreground` here); `muted` is
/// `text-muted-foreground`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpinnerTone {
    Current,
    Muted,
}

/// Lucide's `loader-circle` (ISC), in the default presentation its `<svg>` sets: no fill, a
/// two-unit current-colour stroke with round caps and joins on a 24-unit grid.
static LOADER_CIRCLE: Icon = Icon {
    name: "lucide-loader-circle",
    view: 24.0,
    body: r#"<path d="M21 12a9 9 0 1 1-6.219-8.56" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// A loading spinner, turning clockwise once a second. Callers that draw it on another ink
/// (for example `primary_fg` inside a filled button) chain `.color(..)`.
pub fn spinner(p: &Palette, size: SpinnerSize, tone: SpinnerTone) -> El {
    let ink = match tone {
        SpinnerTone::Current => p.fg,
        SpinnerTone::Muted => p.muted_fg,
    };
    icon(&LOADER_CIRCLE, size.points())
        .role("status")
        .label(labels::label(labels::Label::Loading))
        .color(ink)
        .looping(LoopSpec::rotation(1.0))
}

const SIZES: [(&str, SpinnerSize); 4] = [
    ("xs", SpinnerSize::Xs),
    ("sm", SpinnerSize::Sm),
    ("md", SpinnerSize::Md),
    ("lg", SpinnerSize::Lg),
];

fn size_cell(p: &Palette, name: &str, size: SpinnerSize, tone: SpinnerTone) -> El {
    col().gap(6.0)
        .center()
        .child(text(name).font(type_scale::XS).color(p.muted_fg))
        .child(spinner(p, size, tone))
}

/// Every size in both tones, one row each.
pub fn story(p: &Palette) -> El {
    let mut tones = col().gap(16.0);
    for (tone, label) in [(SpinnerTone::Current, "current"), (SpinnerTone::Muted, "muted")] {
        let mut cells = row().gap(24.0).items_start();
        for (name, size) in SIZES {
            cells = cells.child(size_cell(p, name, size, tone));
        }
        tones = tones.child(
            col().gap(8.0)
                .child(text(label).font(type_scale::XS_MEDIUM).color(p.muted_fg))
                .child(cells),
        );
    }
    tones
}
