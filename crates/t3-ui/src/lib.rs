//! T3 Code's look on Rune. Colours, sizes and type come from `apps/web/src/index.css` upstream
//! (the `:root` and `.dark` blocks); primitives mirror `apps/web/src/components/ui/*`.
//! Features use these and never pick their own colours or font sizes.

pub mod icons;
pub mod palette;
pub mod primitives;
pub mod project_identity;
pub mod type_scale;

pub use palette::{Palette, palette};

/// The fonts the app draws with, bundled so native and wasm match. The web app's `--font-sans`
/// is `-apple-system, BlinkMacSystemFont, "Inter Variable", …` with Inter Variable loaded from
/// `@fontsource-variable/inter`, so off Apple it is Inter: the same Inter 4 variable font here.
/// `--font-mono` is `ui-monospace, "SF Mono", …, "Liberation Mono", monospace`, which Chromium
/// on Linux (where parity captures run) resolves to Liberation Mono. Licences sit beside them in
/// `assets/fonts/` (both SIL OFL 1.1).
pub const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/InterVariable.ttf"),
    include_bytes!("../assets/fonts/LiberationMono-Regular.ttf"),
];

/// Sans and mono family names for `AppSpec::families`, as named inside [`FONTS`].
pub const FAMILIES: (&str, &str) = ("Inter", "Liberation Mono");
