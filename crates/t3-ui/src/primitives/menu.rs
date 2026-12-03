//! Not built yet: card UI-menu in parity/ledger.json.

use crate::Palette;
use rune::{El, text};

pub fn story(p: &Palette) -> El {
    text("menu: not built yet")
        .font(crate::type_scale::XS)
        .color(p.muted_fg)
}
