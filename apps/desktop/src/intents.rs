//! Turns queued intents into state changes. Once `t3-wire` connects, intents that need the
//! server become RPCs here; features never change.

use rune::Tx;
use t3_kernel::{AppState, Intent, Route};

pub fn poll(s: &mut AppState, _now: f64, _tx: &mut Tx) -> bool {
    if s.intents.is_empty() {
        return false;
    }
    for intent in std::mem::take(&mut s.intents) {
        match intent {
            Intent::SelectThread(id) => s.route = Route::Thread(id),
            Intent::OpenSettings => s.route = Route::Settings { page: "General" },
            Intent::CloseSettings => s.route = Route::Home,
            Intent::ToggleSidebar => s.sidebar_open = !s.sidebar_open,
            Intent::ToggleRightPanel => s.right_panel_open = !s.right_panel_open,
            Intent::NewThread { .. } | Intent::SendMessage { .. } | Intent::StopTurn(_) => {
                // Needs the server: lands with the t3-wire client (card W-003).
            }
        }
    }
    true
}
