//! Turns queued intents into state changes. Once `t3-wire` connects, intents that need the
//! server become RPCs here; features never change.

use rune::Tx;
use t3_kernel::{AppState, Intent, Route, ThemeMode};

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
            Intent::SetTheme(mode) => {
                s.theme = mode;
                match mode {
                    ThemeMode::Light => s.dark = false,
                    ThemeMode::Dark => s.dark = true,
                    // TODO: follow the OS appearance (Rune reads it on Linux via the portal);
                    // until then System keeps the current palette.
                    ThemeMode::System => {}
                }
            }
            Intent::NewThread { .. } | Intent::SendMessage { .. } | Intent::StopTurn(_) => {
                // Needs the server: lands with the t3-wire client (card W-003).
            }
            Intent::RespondToApproval { .. }
            | Intent::SelectModel { .. }
            | Intent::ToggleFavoriteModel(_) => {
                // Added by K-001. Needs the server (approval response, thread model, the
                // favoriteModels client setting): lands with W-003.
            }
            Intent::OpenDiff { turn, file } => {
                s.diff = t3_kernel::DiffSelection { turn, file };
                s.right_panel_open = true;
            }
            Intent::CloseDiff => s.right_panel_open = false,
            Intent::SelectDiffTurn(turn) => s.diff = t3_kernel::DiffSelection { turn, file: None },
            Intent::SelectDiffFile(file) => s.diff.file = file,
        }
    }
    true
}
