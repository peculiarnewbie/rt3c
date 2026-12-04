//! The built-in themes' preview colours (`ThemeSettings.tsx`, `themePalettes.ts`).

use rune::{Color, oklch};

pub use crate::palette::ThemePreviewColors;

/// Which of the two built-in appearances a preview draws, as upstream's `ThemeAppearance`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    pub(super) fn dark(self) -> bool {
        matches!(self, Appearance::Dark)
    }
}

/// One built-in theme and both appearances it is defined for, as `ThemeLibrary` lists it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeSwatch {
    pub id: &'static str,
    pub label: &'static str,
    pub light: ThemePreviewColors,
    pub dark: ThemePreviewColors,
}

pub(super) fn hex(value: &str) -> Color {
    rune::color::hex(value).expect("built-in theme hex is valid")
}

/// `[canvas, sidebar, surface, accentSurface, accent, messageSurface, messageAction]`.
macro_rules! theme_colors {
    ($($l:literal, $c:literal, $h:literal);+ $(;)?) => {
        [$(oklch($l, $c, $h)),+]
    };
}

/// The built-in themes, in `ThemeSettings.tsx`'s order: the standard card, then
/// `MAINTAINER_THEMES` (`T3_CHAT_THEME`, `GROVE_THEME`, `OCEAN_THEME`, `EMBER_THEME`,
/// `IRIS_THEME`) from `themePalettes.ts`.
pub fn built_in_themes() -> &'static [ThemeSwatch] {
    use std::sync::OnceLock;
    static THEMES: OnceLock<Vec<ThemeSwatch>> = OnceLock::new();
    THEMES.get_or_init(|| {
        vec![
            // `STANDARD_THEME_PREVIEW_COLORS` in `themePreview.ts` plus `index.css`'s
            // standard surfaces.
            swatch(
                "default",
                "T3 Code",
                [
                    hex("#fcfcfc"),
                    hex("#fafafa"),
                    hex("#ffffff"),
                    hex("#f4f4f5"),
                    hex("#f4f4f5"),
                    hex("#e4e4e7"),
                    hex("#4f46e5"),
                ],
                [
                    hex("#0a0a0a"),
                    hex("#0f0f10"),
                    hex("#121212"),
                    hex("#27272a"),
                    hex("#1c1c1f"),
                    hex("#27272a"),
                    hex("#8b9cff"),
                ],
            ),
            swatch(
                "t3-chat",
                "T3 Chat",
                theme_colors![0.982446, 0.010114, 325.653; 0.928886, 0.031178, 322.592; 0.971835, 0.012884, 321.894; 0.939552, 0.024286, 321.664; 0.591646, 0.217985, 0.584; 0.926746, 0.037898, 332.6; 0.591646, 0.217985, 0.584],
                theme_colors![0.22813, 0.020366, 307.469; 0.185778, 0.019368, 322.159; 0.267101, 0.02016, 311.799; 0.364912, 0.050794, 308.491; 0.460685, 0.185347, 4.099; 0.273791, 0.025541, 309.079; 0.460685, 0.185347, 4.099],
            ),
            swatch(
                "grove",
                "Grove",
                theme_colors![0.972369, 0.005497, 157.15; 0.936464, 0.014601, 163.554; 0.972369, 0.005497, 157.15; 0.909438, 0.021521, 164.612; 0.523295, 0.112292, 158.089; 0.891377, 0.026164, 164.929; 0.535028, 0.106403, 77.549],
                theme_colors![0.260865, 0.02152, 162.75; 0.309925, 0.032827, 160.944; 0.260865, 0.02152, 162.75; 0.437021, 0.060312, 158.962; 0.796228, 0.133058, 157.319; 0.470111, 0.067221, 158.676; 0.791603, 0.129713, 83.299],
            ),
            swatch(
                "ocean",
                "Ocean",
                theme_colors![0.974199, 0.002856, 241.597; 0.939254, 0.01193, 241.729; 0.974199, 0.002856, 241.597; 0.91295, 0.018827, 241.836; 0.536684, 0.120219, 247.01; 0.895373, 0.023469, 241.913; 0.493961, 0.08175, 201.584],
                theme_colors![0.242641, 0.024125, 250.573; 0.290387, 0.032043, 247.274; 0.242641, 0.024125, 250.573; 0.413315, 0.051874, 243.855; 0.758933, 0.105833, 241.548; 0.445224, 0.056936, 243.413; 0.793363, 0.105022, 199.893],
            ),
            swatch(
                "ember",
                "Ember",
                theme_colors![0.976527, 0.002685, 60.725; 0.942267, 0.01151, 50.785; 0.976527, 0.002685, 60.725; 0.916502, 0.01832, 49.597; 0.552831, 0.129438, 44.656; 0.899296, 0.022939, 49.163; 0.516323, 0.161628, 24.82],
                theme_colors![0.245899, 0.019144, 42.044; 0.293349, 0.029554, 46.882; 0.245899, 0.019144, 42.044; 0.416048, 0.055354, 50.484; 0.762174, 0.124117, 52.082; 0.447961, 0.061874, 50.849; 0.747955, 0.135578, 29.432],
            ),
            swatch(
                "iris",
                "Iris",
                theme_colors![0.976531, 0.003855, 303.226; 0.941387, 0.014687, 300.474; 0.976531, 0.003855, 303.226; 0.914882, 0.022965, 299.986; 0.525348, 0.15373, 294.176; 0.897143, 0.028558, 299.758; 0.516084, 0.185229, 340.776],
                theme_colors![0.225975, 0.031062, 293.741; 0.266743, 0.044689, 294.138; 0.225975, 0.031062, 293.741; 0.372436, 0.07841, 294.204; 0.671712, 0.169136, 293.929; 0.399975, 0.086965, 294.177; 0.789904, 0.130063, 337.621],
            ),
        ]
    })
}

/// A built-in theme from its seven role colours in each appearance.
fn swatch(id: &'static str, label: &'static str, light: [Color; 7], dark: [Color; 7]) -> ThemeSwatch {
    let make = |colors: [Color; 7]| {
        let [canvas, sidebar, surface, accent_surface, accent, message_surface, message_action] =
            colors;
        ThemePreviewColors {
            canvas,
            sidebar,
            surface,
            accent_surface,
            accent,
            message_surface,
            message_action,
        }
    };
    ThemeSwatch {
        id,
        label,
        light: make(light),
        dark: make(dark),
    }
}

/// The role colours for `appearance` on `theme`.
pub fn colors_of(theme: &ThemeSwatch, appearance: Appearance) -> &ThemePreviewColors {
    match appearance {
        Appearance::Light => &theme.light,
        Appearance::Dark => &theme.dark,
    }
}
