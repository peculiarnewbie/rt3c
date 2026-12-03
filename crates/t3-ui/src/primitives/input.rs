//! Not built yet: card UI-input in parity/ledger.json.

use crate::Palette;
use rune::{El, text};

pub fn story(p: &Palette) -> El {
    text("input: not built yet")
        .font(crate::type_scale::XS)
        .color(p.muted_fg)
}
