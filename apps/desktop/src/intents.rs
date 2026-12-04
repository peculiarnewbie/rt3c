//! Turns queued intents into state changes and forwards server-bound intents to `t3-runtime`.
//!
//! Live mode is configured by environment on native and by the page's query string on web:
//!
//! | native              | web (`?…`)  | meaning                                              |
//! | ------------------- | ----------- | ---------------------------------------------------- |
//! | `T3_SERVER_URL`     | `server`    | server base URL; unset keeps the offline fixtures    |
//! | `T3_SERVER_TOKEN`   | `token`     | bearer session token (`Auth::Bearer`)                |
//! | `T3_PAIRING_TOKEN`  | `pairing`   | pairing credential, exchanged once at `/oauth/token` |
//! |                     |             | for a DPoP-bound access token (`Auth::Bootstrap`)    |
//!
//! With neither token, it connects with `Auth::None` (an unauthenticated server, or same-origin
//! cookies in the browser). On web, an empty `server=` means the page's own origin.
//!
//! With a server configured, the first `poll` starts a `t3_runtime::RuntimeHandle` stored in
//! `s.slots`, drains server snapshots/events into `s.model`, subscribes to the active thread on
//! `Intent::SelectThread`, and dispatches `SendMessage`, `StopTurn`, `NewThread`,
//! `RespondToApproval`, and `SelectModel` to the server. The runtime calls Rune's `Waker` (handed
//! to [`setup`]) whenever an update is queued, so an idle window polls and redraws only then.
//! Without a server (offline dev and all `--snap` scenes), `s.model` stays on the deterministic
//! fixture data.

use rune::{Tx, Waker};
use t3_kernel::{AppState, Intent, Model, Route, ThemeMode};
use t3_runtime::{Auth, DpopKeyPair, RuntimeConfig, RuntimeHandle};

#[derive(Default)]
struct LiveSlot {
    initialized: bool,
    /// Rune's wake handle from `AppSpec::setup`; the runtime calls it from its own task.
    waker: Option<Waker>,
    handle: Option<RuntimeHandle>,
}

/// `AppSpec::setup`: keeps Rune's waker so live server updates wake an idle window.
pub fn setup(s: &mut AppState, wake: Waker) {
    s.slots.get_mut::<LiveSlot>().waker = Some(wake);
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
        let handle = match slot.waker.clone() {
            Some(wake) => RuntimeHandle::start_with_wake(cfg, wake),
            None => RuntimeHandle::start(cfg),
        };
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

/// Picks the auth mode from the optional bearer and pairing tokens (bearer wins when both are
/// given, since it needs no exchange).
fn auth_from(token: Option<String>, pairing: Option<String>) -> Auth {
    let non_empty = |v: Option<String>| v.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    if let Some(token) = non_empty(token) {
        return Auth::Bearer(token);
    }
    if let Some(credential) = non_empty(pairing) {
        // A pairing token is exchanged at `/oauth/token`; bind it with DPoP when the CSPRNG
        // works, as upstream does, else fall back to a plain bearer exchange.
        let dpop = DpopKeyPair::generate().ok();
        return Auth::Bootstrap { credential, dpop };
    }
    Auth::None
}

#[cfg(not(target_arch = "wasm32"))]
fn read_env_config() -> Option<RuntimeConfig> {
    let base_url = std::env::var("T3_SERVER_URL").ok()?;
    let base_url = base_url.trim().to_owned();
    if base_url.is_empty() {
        return None;
    }
    let auth = auth_from(
        std::env::var("T3_SERVER_TOKEN").ok(),
        std::env::var("T3_PAIRING_TOKEN").ok(),
    );
    Some(RuntimeConfig::new(base_url, auth))
}

#[cfg(target_arch = "wasm32")]
fn read_env_config() -> Option<RuntimeConfig> {
    let location = web_sys::window()?.location();
    let params = web_sys::UrlSearchParams::new_with_str(&location.search().ok()?).ok()?;
    let server = params.get("server")?;
    let server = server.trim();
    let base_url = if server.is_empty() {
        location.origin().ok()?
    } else {
        server.to_owned()
    };
    let auth = auth_from(params.get("token"), params.get("pairing"));
    Some(RuntimeConfig::new(base_url, auth))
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
