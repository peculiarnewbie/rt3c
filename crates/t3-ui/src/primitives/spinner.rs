//! Not built yet: card UI-spinner in parity/ledger.json.

use crate::Palette;
use rune::{El, text};

pub fn story(p: &Palette) -> El {
    text("spinner: not built yet")
        .font(crate::type_scale::XS)
        .color(p.muted_fg)
}
