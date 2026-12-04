//! Turns queued intents into state changes and forwards server-bound intents to `t3-runtime`.
//!
//! When `T3_SERVER_URL` is set (and optionally `T3_SERVER_TOKEN`), the first `poll` starts a
//! live `t3_runtime::RuntimeHandle` stored in `s.slots`, drains server snapshots/events into
//! `s.model`, subscribes to the active thread on `Intent::SelectThread`, and dispatches
//! `SendMessage`, `StopTurn`, `NewThread`, `RespondToApproval`, and `SelectModel` to the server.
//! When `T3_SERVER_URL` is unset (offline dev and all `--snap` scenes), `s.model` stays on the
//! deterministic fixture data.

use rune::Tx;
use t3_kernel::{AppState, Intent, Model, Route, ThemeMode};
use t3_runtime::{Auth, RuntimeConfig, RuntimeHandle};

#[derive(Default)]
struct LiveSlot {
    initialized: bool,
    handle: Option<RuntimeHandle>,
}

fn ensure_live_handle(s: &mut AppState) -> bool {
    let already_init = s.slots.get::<LiveSlot>().is_some_and(|slot| slot.initialized);
    if already_init {
        return false;
    }

    let config = read_env_config();
    let slot = s.slots.get_mut::<LiveSlot>();
    slot.initialized = true;
    if let Some(cfg) = config {
        let handle = RuntimeHandle::start(cfg);
        if let Route::Thread(ref id) = s.route {
            handle.select_thread(Some(id.clone()));
        }
        slot.handle = Some(handle);
        // Clear fixture data so the live server fills the model cleanly.
        s.model = Model::default();
        s.route = Route::Home;
        return true;
    }
    false
}

#[cfg(not(target_arch = "wasm32"))]
fn read_env_config() -> Option<RuntimeConfig> {
    let base_url = std::env::var("T3_SERVER_URL").ok()?;
    let base_url = base_url.trim().to_owned();
    if base_url.is_empty() {
        return None;
    }
    let auth = match std::env::var("T3_SERVER_TOKEN") {
        Ok(tok) if !tok.trim().is_empty() => Auth::Bearer(tok.trim().to_owned()),
        _ => Auth::None,
    };
    Some(RuntimeConfig::new(base_url, auth))
}

#[cfg(target_arch = "wasm32")]
fn read_env_config() -> Option<RuntimeConfig> {
    None
}

pub fn poll(s: &mut AppState, _now: f64, _tx: &mut Tx) -> bool {
    let mut dirty = ensure_live_handle(s);

    // Drain any server updates that arrived since the last frame.
    let live_changed = s
        .slots
        .get::<LiveSlot>()
        .and_then(|slot| slot.handle.as_ref())
        .is_some_and(|handle| handle.drain_into(&mut s.model));
    if live_changed {
        dirty = true;
        // If we started on Home and threads just arrived, keep Home until the user picks one.
    }

    if s.intents.is_empty() {
        return dirty;
    }

    for intent in std::mem::take(&mut s.intents) {
        match intent {
            Intent::SelectThread(id) => {
                if let Some(handle) = s.slots.get::<LiveSlot>().and_then(|slot| slot.handle.as_ref()) {
                    s.model.messages.clear();
                    s.model.work_log.clear();
                    s.model.approvals.clear();
                    s.model.turn_diffs.clear();
                    handle.select_thread(Some(id.clone()));
                }
                s.route = Route::Thread(id);
            }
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
            intent @ (Intent::NewThread { .. }
            | Intent::SendMessage { .. }
            | Intent::StopTurn(_)
            | Intent::RespondToApproval { .. }
            | Intent::SelectModel { .. }) => {
                if let Some(handle) = s.slots.get::<LiveSlot>().and_then(|slot| slot.handle.as_ref()) {
                    handle.send_intent(intent);
                }
            }
            Intent::ToggleFavoriteModel(_) => {
                // Persisting client-side favoriteModels setting is not wired yet.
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
