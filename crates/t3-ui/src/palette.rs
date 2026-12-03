//! Semantic colours, named as the web app's CSS variables (`--background` is `bg`, and so on).
//! Source: upstream `apps/web/src/index.css`, `:root` (light) and `.dark`.

use rune::Color;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color,
    pub fg: Color,
    pub card: Color,
    pub popover: Color,
    pub primary: Color,
    pub primary_fg: Color,
    pub muted: Color,
    pub muted_fg: Color,
    pub accent: Color,
    pub border: Color,
    pub input: Color,
    pub destructive: Color,
    pub sidebar: Color,
    pub sidebar_row_hover: Color,
    pub sidebar_row_selected: Color,
}

fn c(hex: &str) -> Color {
    rune::color::hex(hex).expect("palette hex is valid")
}

/// Tailwind v4 zinc/neutral steps the CSS references (`--color-zinc-25` is T3's own step).
mod tw {
    pub const ZINC_25: &str = "#fcfcfd";
    pub const ZINC_50: &str = "#fafafa";
    pub const ZINC_100: &str = "#f4f4f5";
    pub const ZINC_200: &str = "#e4e4e7";
    pub const ZINC_300: &str = "#d4d4d8";
    pub const ZINC_500: &str = "#71717a";
    pub const ZINC_900: &str = "#18181b";
    pub const NEUTRAL_100: &str = "#f5f5f5";
    pub const NEUTRAL_400: &str = "#a3a3a3";
    pub const NEUTRAL_950: &str = "#0a0a0a";
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        let card = c(tw::NEUTRAL_950).mix(Color::WHITE, 0.03);
        let white = |a: f32| Color::WHITE.alpha(a);
        Palette {
            bg: Color::BLACK,
            fg: c(tw::NEUTRAL_100),
            card,
            popover: card,
            primary: rune::oklch(0.571, 0.21, 264.0),
            primary_fg: Color::WHITE,
            muted: white(0.03),
            muted_fg: c(tw::NEUTRAL_400),
            accent: white(0.04),
            border: white(0.08),
            input: white(0.11),
            destructive: rune::oklch(0.637, 0.237, 25.3),
            sidebar: card,
            sidebar_row_hover: white(0.04),
            sidebar_row_selected: white(0.03),
        }
    } else {
        Palette {
            bg: c(tw::ZINC_25),
            fg: c(tw::ZINC_900),
            card: Color::WHITE,
            popover: Color::WHITE,
            primary: rune::oklch(0.488, 0.217, 264.0),
            primary_fg: Color::WHITE,
            muted: c(tw::ZINC_50),
            muted_fg: c(tw::ZINC_500),
            accent: c(tw::ZINC_100),
            border: c(tw::ZINC_200),
            input: c(tw::ZINC_300),
            destructive: rune::oklch(0.577, 0.245, 27.3),
            sidebar: c(tw::ZINC_50),
            sidebar_row_hover: c(tw::ZINC_25),
            sidebar_row_selected: Color::WHITE,
        }
    }
}
