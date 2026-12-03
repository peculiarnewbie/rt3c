//! One file per primitive, each mirroring `apps/web/src/components/ui/<name>.tsx` upstream.
//! Every file exports `pub fn story(p: &Palette) -> El`: its variants side by side, shown by the
//! `ui-gallery` scene (`rt3c --snap out.png --scene ui-gallery`). The list below is fixed so
//! cards that fill in a primitive never edit this file (regenerate with scripts/stub-primitives.sh).

pub mod badge;
mod base;
pub mod checkbox;
pub mod dialog;
pub mod empty;
pub mod input;
pub mod kbd;
pub mod menu;
pub mod select;
pub mod settings;
pub mod spinner;
pub mod switch;
pub mod textarea;
pub mod toast;
pub mod tooltip;

pub use base::*;

use crate::Palette;
use rune::El;

/// Every primitive's story, in gallery order.
pub fn stories() -> Vec<(&'static str, fn(&Palette) -> El)> {
    vec![
        ("button", base::story),
        ("badge", badge::story),
        ("kbd", kbd::story),
        ("spinner", spinner::story),
        ("switch", switch::story),
        ("checkbox", checkbox::story),
        ("input", input::story),
        ("textarea", textarea::story),
        ("tooltip", tooltip::story),
        ("menu", menu::story),
        ("dialog", dialog::story),
        ("select", select::story),
        ("toast", toast::story),
        ("empty", empty::story),
        ("settings", settings::story),
    ]
}
