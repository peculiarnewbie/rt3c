//! Semantic colours, named as the web app's CSS variables (`--background` is `bg`, and so on).
//! Source: upstream `apps/web/src/index.css`, `:root` (light), its `@variant dark`, and the
//! `[data-app-sidebar]` block, which re-themes everything inside the sidebar.
//!
//! The dark theme defines its fills as white at a few percent (`--alpha(white / 4%)`). A browser
//! blends those in sRGB; Rune blends in linear light, where 4% white over black comes out far
//! brighter. So every translucent CSS colour here is flattened onto the surface it sits on, as
//! Chromium paints it ([`over`]): opaque, so it draws the same in either blend mode. Checked
//! against captures of the web app (`parity/`).

use rune::Color;
use rune::color::{srgb_decode, srgb_encode};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color,
    pub fg: Color,
    pub card: Color,
    pub popover: Color,
    pub primary: Color,
    pub primary_fg: Color,
    pub secondary: Color,
    pub secondary_fg: Color,
    pub muted: Color,
    pub muted_fg: Color,
    pub accent: Color,
    pub border: Color,
    pub input: Color,
    pub destructive: Color,
    /// `--message-surface`: the user message bubble.
    pub message: Color,
    pub sidebar: Color,
    pub sidebar_fg: Color,
    pub sidebar_muted_fg: Color,
    pub sidebar_border: Color,
    pub sidebar_row_hover: Color,
    /// The open thread's row (`--sidebar-row-active`).
    pub sidebar_row_active: Color,
    /// A row picked in a multi-selection (`--sidebar-row-selected`).
    pub sidebar_row_selected: Color,
    /// The inset ring on active and selected rows (`light:ring-sidebar-border/70`); transparent
    /// in dark.
    pub sidebar_row_ring: Color,
}

fn c(hex: &str) -> Color {
    rune::color::hex(hex).expect("palette hex is valid")
}

/// `c` at opacity `a` over the opaque `bg`, as Chromium paints it in sRGB: Skia keeps the alpha
/// in 8 bits, premultiplies the colour into 8 bits, adds the backdrop's share and rounds. Opaque,
/// so it paints the same in linear and sRGB blending. Use it for any CSS `x / N%` fill on a
/// known surface.
pub fn over(bg: Color, c: Color, a: f32) -> Color {
    let a = (a * 255.0).round() / 255.0;
    let m = |b: f32, f: f32| {
        srgb_decode(
            ((a * srgb_encode(f) * 255.0).round() + (1.0 - a) * srgb_encode(b) * 255.0).round()
                / 255.0,
        )
    };
    Color {
        r: m(bg.r, c.r),
        g: m(bg.g, c.g),
        b: m(bg.b, c.b),
        a: 1.0,
    }
}

/// CSS `color-mix(in srgb, a (1-t), b t)` of two opaque colours.
pub fn mix_srgb(a: Color, b: Color, t: f32) -> Color {
    let m = |x: f32, y: f32| {
        srgb_decode((((1.0 - t) * srgb_encode(x) + t * srgb_encode(y)) * 255.0).round() / 255.0)
    };
    Color {
        r: m(a.r, b.r),
        g: m(a.g, b.g),
        b: m(a.b, b.b),
        a: 1.0,
    }
}

/// Tailwind v4 steps the CSS references, as Tailwind defines them (`--color-zinc-25` is T3's own).
mod tw {
    use rune::{Color, oklch};
    pub fn zinc_25() -> Color {
        oklch(0.992, 0.0, 0.0)
    }
    pub fn zinc_50() -> Color {
        oklch(0.985, 0.0, 0.0)
    }
    pub fn zinc_100() -> Color {
        oklch(0.967, 0.001, 286.375)
    }
    pub fn zinc_200() -> Color {
        oklch(0.92, 0.004, 286.32)
    }
    pub fn zinc_300() -> Color {
        oklch(0.871, 0.006, 286.286)
    }
    pub fn zinc_500() -> Color {
        oklch(0.552, 0.016, 285.938)
    }
    pub fn zinc_800() -> Color {
        oklch(0.274, 0.006, 286.033)
    }
    pub fn zinc_900() -> Color {
        oklch(0.21, 0.006, 285.885)
    }
    pub fn neutral_100() -> Color {
        oklch(0.97, 0.0, 0.0)
    }
    pub fn neutral_400() -> Color {
        oklch(0.708, 0.0, 0.0)
    }
    pub fn neutral_950() -> Color {
        oklch(0.145, 0.0, 0.0)
    }
    pub fn red_500() -> Color {
        oklch(0.637, 0.237, 25.331)
    }
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        let bg = Color::BLACK;
        let white = |a: f32| over(bg, Color::WHITE, a);
        // `color-mix(in srgb, neutral-950 97%, white)`
        let card = mix_srgb(tw::neutral_950(), Color::WHITE, 0.03);
        // `[data-app-sidebar]`: the sidebar is true black with its own foregrounds, and its
        // rows are its foreground at 8% / 11% / 7%.
        let sidebar = Color::BLACK;
        let sidebar_fg = c("#f1f3f7");
        Palette {
            bg,
            fg: tw::neutral_100(),
            card,
            popover: card,
            primary: rune::oklch(0.571, 0.21, 264.0),
            primary_fg: Color::WHITE,
            secondary: white(0.03),
            secondary_fg: tw::neutral_100(),
            muted: white(0.03),
            muted_fg: tw::neutral_400(),
            accent: white(0.04),
            border: white(0.08),
            input: white(0.11),
            // `color-mix(in srgb, red-500 90%, white)`
            destructive: mix_srgb(tw::red_500(), Color::WHITE, 0.10),
            // `color-mix(in srgb, neutral-950 92%, white)`
            message: mix_srgb(tw::neutral_950(), Color::WHITE, 0.08),
            sidebar,
            sidebar_fg,
            sidebar_muted_fg: c("#a3a3a3"),
            sidebar_border: over(sidebar, Color::WHITE, 0.08),
            sidebar_row_hover: over(sidebar, sidebar_fg, 0.08),
            sidebar_row_active: over(sidebar, sidebar_fg, 0.11),
            sidebar_row_selected: over(sidebar, sidebar_fg, 0.07),
            sidebar_row_ring: Color::TRANSPARENT,
        }
    } else {
        Palette {
            bg: tw::zinc_25(),
            fg: tw::zinc_900(),
            card: Color::WHITE,
            popover: Color::WHITE,
            primary: rune::oklch(0.488, 0.217, 264.0),
            primary_fg: Color::WHITE,
            secondary: tw::zinc_50(),
            secondary_fg: tw::zinc_800(),
            muted: tw::zinc_50(),
            muted_fg: tw::zinc_500(),
            accent: tw::zinc_100(),
            border: tw::zinc_200(),
            input: tw::zinc_300(),
            destructive: tw::red_500(),
            // `color-mix(in srgb, zinc-200 55%, zinc-100)`
            message: mix_srgb(tw::zinc_200(), tw::zinc_100(), 0.45),
            sidebar: tw::zinc_50(),
            sidebar_fg: tw::zinc_900(),
            sidebar_muted_fg: tw::zinc_500(),
            sidebar_border: tw::zinc_200(),
            sidebar_row_hover: tw::zinc_25(),
            sidebar_row_active: Color::WHITE,
            sidebar_row_selected: Color::WHITE,
            sidebar_row_ring: over(Color::WHITE, tw::zinc_200(), 0.7),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(c: Color) -> String {
        c.hex()[..7].to_owned()
    }

    /// Chromium's own pixels for the CSS behind each colour (each expression drawn as a swatch in
    /// Playwright's headless Chromium and read back).
    #[test]
    fn matches_chromium() {
        let d = palette(true);
        let cases = [
            (d.card, "#111111"),
            (d.muted, "#080808"),
            (d.accent, "#0a0a0a"),
            (d.border, "#141414"),
            (d.input, "#1c1c1c"),
            (d.muted_fg, "#a1a1a1"),
            (d.fg, "#f5f5f5"),
            (d.primary, "#346bf1"),
            (d.destructive, "#fb414a"),
            (d.sidebar_row_hover, "#131313"),
            (d.sidebar_row_active, "#1a1b1b"),
            (d.sidebar_row_selected, "#111111"),
        ];
        let l = palette(false);
        let light = [
            (l.bg, "#fcfcfc"),
            (l.fg, "#18181b"),
            (l.muted_fg, "#71717b"),
            (l.accent, "#f4f4f5"),
            (l.border, "#e4e4e7"),
            (l.input, "#d4d4d8"),
            (l.primary, "#1b4ed8"),
            (l.destructive, "#fb2c36"),
            (l.sidebar, "#fafafa"),
            (l.sidebar_row_ring, "#ececee"),
        ];
        for (got, want) in cases.into_iter().chain(light) {
            assert_eq!(hex(got), want);
        }
    }
}
