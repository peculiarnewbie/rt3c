//! T3 Code's look on Rune. Colours, sizes and type come from `apps/web/src/index.css` upstream
//! (the `:root` and `.dark` blocks); primitives mirror `apps/web/src/components/ui/*`.
//! Features use these and never pick their own colours or font sizes.

pub mod palette;
pub mod primitives;
pub mod type_scale;

pub use palette::{Palette, palette};
