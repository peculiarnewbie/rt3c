//! Window-wide shortcuts from upstream `apps/web/src/keybindings.ts` defaults. Only the ones
//! with a built feature are bound; the rest arrive with their features.

use rune::{KeyEvent, Tx};
use t3_kernel::AppState;

/// `mod+k` toggles the command palette (upstream `commandPalette.toggle`).
pub fn capture(s: &mut AppState, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if ev.is_command('k') && !ev.mods.shift && !ev.mods.alt {
        if s.slots.get::<t3_feature_command_palette::PaletteState>().is_some_and(|p| p.open) {
            t3_feature_command_palette::close(s);
        } else {
            t3_feature_command_palette::open(s);
        }
        return true;
    }
    false
}
