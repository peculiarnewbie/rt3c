//! The colours a theme preview paints: a theme's seven role colours, and the translucent inks
//! `ThemeWireframe.tsx` and `ThemePreviewCircles.tsx` lay over them, flattened onto the role
//! colour each sits on as Chromium paints it (see the module above for why).

use rune::Color;
use rune::color::{srgb_decode, srgb_encode};

use super::over;

/// The seven colour roles `ThemeCards` preview, from a theme's `ThemeColors`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemePreviewColors {
    pub canvas: Color,
    pub sidebar: Color,
    pub surface: Color,
    pub accent_surface: Color,
    pub accent: Color,
    pub message_surface: Color,
    pub message_action: Color,
}

/// What `ThemeWireframe` paints over a theme's role colours, flattened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewInk {
    /// `ThemeWireframe`'s `line`, `rgb(127 127 127 / 0.25)`, over the canvas: the two
    /// conversation lines.
    pub line_on_canvas: Color,
    /// `line` over the surface: the `inset 0 0 0 1px` edge of the selected sidebar row, the
    /// composer and the right panel, and the panel's label lines.
    pub line_on_surface: Color,
    /// `messageSurface` at `opacity: 0.7` and `0.5` over the sidebar: the two quieter rows.
    pub sidebar_rows: [Color; 2],
    /// The composer's placeholder pill: `line` at `opacity: 0.7` over the surface.
    pub placeholder: Color,
    /// The right panel's status dots at `opacity: 0.55` over the surface: `#34d399`,
    /// `messageAction`, `#fbbf24`.
    pub dots: [Color; 3],
}

/// `ThemeWireframe`'s `line` colour, before its 25% alpha.
fn line_gray() -> Color {
    rune::color::hex("#7f7f7f").expect("valid hex")
}

/// `rgb(127 127 127 / 0.25)`'s alpha.
const LINE_ALPHA: f32 = 0.25;

impl ThemePreviewColors {
    /// `ThemePreviewCircle`'s fill under its glows, for the `dark` or light appearance:
    /// `color-mix(in oklab, canvas 80%, baseTarget)` from `THEME_PREVIEW_RENDER_SPECS`
    /// (`baseTarget` is `#ffffff` light, `#09090b` dark).
    pub fn circle_base(&self, dark: bool) -> Color {
        let target = if dark {
            rune::color::hex("#09090b").expect("valid hex")
        } else {
            Color::WHITE
        };
        mix_oklab(self.canvas, target, 0.2)
    }

    /// The wireframe's inks over these colours.
    pub fn ink(&self) -> PreviewInk {
        let line = line_gray();
        let dot = |c: Color| over(self.surface, c, 0.55);
        PreviewInk {
            line_on_canvas: over(self.canvas, line, LINE_ALPHA),
            line_on_surface: over(self.surface, line, LINE_ALPHA),
            sidebar_rows: [
                over(self.sidebar, self.message_surface, 0.7),
                over(self.sidebar, self.message_surface, 0.5),
            ],
            placeholder: over(self.surface, line, LINE_ALPHA * 0.7),
            dots: [
                dot(rune::color::hex("#34d399").expect("valid hex")),
                dot(self.message_action),
                dot(rune::color::hex("#fbbf24").expect("valid hex")),
            ],
        }
    }
}

/// CSS `color-mix(in oklab, a (1-t), b t)` of two opaque colours, rounded to the 8-bit sRGB
/// pixel Chromium paints.
fn mix_oklab(a: Color, b: Color, t: f32) -> Color {
    let [al, aa, ab, _] = a.to_oklab();
    let [bl, ba, bb, _] = b.to_oklab();
    let m = |x: f32, y: f32| x + (y - x) * t;
    let mixed = Color::from_oklab([m(al, bl), m(aa, ba), m(ab, bb), 1.0]);
    let q = |v: f32| srgb_decode((srgb_encode(v) * 255.0).round() / 255.0);
    Color {
        r: q(mixed.r),
        g: q(mixed.g),
        b: q(mixed.b),
        a: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(c: Color) -> String {
        c.hex()[..7].to_owned()
    }

    fn c(h: &str) -> Color {
        rune::color::hex(h).unwrap()
    }

    /// One channel either side: Chromium composites an `opacity` layer in floats.
    fn near(got: &str, want: &str) -> bool {
        (1..7).step_by(2).all(|i| {
            let a = u8::from_str_radix(&got[i..i + 2], 16).unwrap();
            let b = u8::from_str_radix(&want[i..i + 2], 16).unwrap();
            a.abs_diff(b) <= 1
        })
    }

    /// The standard theme's previews, each piece drawn as a swatch in headless Chromium and read
    /// back (`parity/README.md`, "Checking a colour").
    #[test]
    fn standard_theme_ink_matches_chromium() {
        let light = ThemePreviewColors {
            canvas: c("#fcfcfc"),
            sidebar: c("#fafafa"),
            surface: c("#ffffff"),
            accent_surface: c("#f4f4f5"),
            accent: c("#f4f4f5"),
            message_surface: c("#e4e4e7"),
            message_action: c("#4f46e5"),
        };
        let dark = ThemePreviewColors {
            canvas: c("#0a0a0a"),
            sidebar: c("#0f0f10"),
            surface: c("#121212"),
            accent_surface: c("#27272a"),
            accent: c("#1c1c1f"),
            message_surface: c("#27272a"),
            message_action: c("#8b9cff"),
        };
        let cases = [
            (light, false, ["#fdfdfd", "#dddddd", "#dfdfdf", "#ebebed", "#efeff1", "#e8e8e8", "#90e7c7", "#9e99f1", "#fddc87"]),
            (dark, true, ["#0a0a0a", "#272727", "#2d2d2d", "#1f1f21", "#1b1b1d", "#242424", "#257c5c", "#545e94", "#92711c"]),
        ];
        for (colors, is_dark, want) in cases {
            let ink = colors.ink();
            let got = [
                colors.circle_base(is_dark),
                ink.line_on_canvas,
                ink.line_on_surface,
                ink.sidebar_rows[0],
                ink.sidebar_rows[1],
                ink.placeholder,
                ink.dots[0],
                ink.dots[1],
                ink.dots[2],
            ]
            .map(hex);
            for (got, want) in got.iter().zip(want) {
                assert!(near(got, want), "{got} vs {want}");
            }
        }
    }
}
