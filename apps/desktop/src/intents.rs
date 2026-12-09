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
//! `RespondToApproval`, and `SelectModel` to the server. Thread actions (pin, settle, snooze,
//! reorder, rename, archive, …) go through `t3_kernel::apply_thread_action`: the model shows
//! them at once where upstream does, and the resolved intent goes to the server (when live);
//! the copy actions write the clipboard. `SetSidebarSearch` sets `s.sidebar_search` and asks the
//! server for message matches. The runtime calls Rune's `Waker` (handed
//! to [`setup`]) whenever an update is queued, so an idle window polls and redraws only then.
//! Without a server (offline dev and all `--snap` scenes), `s.model` stays on the deterministic
//! fixture data.
//!
//! [`SystemTheme`] makes `ThemeMode::System` follow the OS appearance.

use std::cell::Cell;

use rune::{Tx, Waker};
use t3_kernel::{AppState, Intent, Model, Route, ThemeMode, ThreadActionOutcome};
use t3_runtime::{Auth, DpopKeyPair, RuntimeConfig, RuntimeHandle};

#[derive(Default)]
struct LiveSlot {
    initialized: bool,
    /// Rune's wake handle from `AppSpec::setup`; the runtime calls it from its own task.
    waker: Option<Waker>,
    handle: Option<RuntimeHandle>,
}

/// `AppSpec::setup`: keeps Rune's waker so live server updates and OS appearance changes wake
/// an idle window.
pub fn setup(s: &mut AppState, wake: Waker) {
    s.slots.get_mut::<SystemTheme>().waker = Some(wake.clone());
    s.slots.get_mut::<LiveSlot>().waker = Some(wake);
}

/// `ThemeMode::System` following the OS appearance, as upstream's `useTheme` follows
/// `prefers-color-scheme` (a new user's theme is `"system"`).
///
/// Rune reports the OS appearance only to the view ([`rune::Cx::system_dark`]) and re-runs the
/// view when it changes, so the shell's view hands what it sees to [`observe_system_dark`],
/// which wakes the window only when that would change `s.dark`; the next `poll` applies it
/// ([`apply_system_theme`]). An idle window stays idle: nothing redraws until the OS flips.
#[derive(Default)]
pub(crate) struct SystemTheme {
    /// The OS appearance the view last saw; `None` before the first view.
    seen: Cell<Option<bool>>,
    /// The `s.dark` that the theme code last set (the initial state's to begin with). When
    /// `s.dark` differs, something else chose it (a `--scene` that sets the light or dark
    /// palette itself), and System leaves that choice alone, so scenes stay deterministic.
    applied: bool,
    waker: Option<Waker>,
}

/// Records `s.dark` as the theme code's own choice; [`crate::app`]'s initial state calls it.
pub(crate) fn init_theme(s: &mut AppState) {
    s.slots.get_mut::<SystemTheme>().applied = s.dark;
}

/// What the view saw of the OS appearance. Wakes `poll` when System should switch palettes.
pub(crate) fn observe_system_dark(s: &AppState, system_dark: bool) {
    let Some(slot) = s.slots.get::<SystemTheme>() else {
        return;
    };
    if slot.seen.replace(Some(system_dark)) == Some(system_dark) {
        return;
    }
    let follows = s.theme == ThemeMode::System && s.dark == slot.applied;
    if follows
        && s.dark != system_dark
        && let Some(wake) = &slot.waker
    {
        wake();
    }
}

/// Switches `s.dark` to the OS appearance the view last saw, under `ThemeMode::System`.
fn apply_system_theme(s: &mut AppState) -> bool {
    let theme = s.theme;
    let slot = s.slots.get_mut::<SystemTheme>();
    let Some(system_dark) = slot.seen.get() else {
        return false;
    };
    if theme != ThemeMode::System || s.dark != slot.applied || s.dark == system_dark {
        return false;
    }
    slot.applied = system_dark;
    s.dark = system_dark;
    true
}

/// `Intent::SetTheme`: Light and Dark force the palette; System takes the OS appearance (or
/// keeps the current palette until the view has seen it).
fn set_theme(s: &mut AppState, mode: ThemeMode) {
    let slot = s.slots.get_mut::<SystemTheme>();
    let dark = match mode {
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
        ThemeMode::System => slot.seen.get().unwrap_or(s.dark),
    };
    slot.applied = dark;
    s.theme = mode;
    s.dark = dark;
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
        // Live opens on Home: the start route is the fixture's thread, which the server lacks.
        slot.handle = Some(handle);
        // Clear fixture data so the live server fills the model cleanly.
        s.model = Model::default();
        // Snooze times fall on the user's calendar; fixtures stay on UTC.
        s.model.local_zone = t3_runtime::local_zone();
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
    let window = web_sys::window()?;
    let location = window.location();
    let params = web_sys::UrlSearchParams::new_with_str(&location.search().ok()?).ok()?;
    let Some(server) = params.get("server") else {
        return desktop_bridge_config(&window);
    };
    let server = server.trim();
    let base_url = if server.is_empty() {
        location.origin().ok()?
    } else {
        server.to_owned()
    };
    let auth = auth_from(params.get("token"), params.get("pairing"));
    Some(RuntimeConfig::new(base_url, auth))
}

/// Inside T3 Code's desktop app as a custom frontend (View → Use Custom Frontend…): the app
/// serves this page at `t3code://app` and its desktop bridge supplies the local backend, as
/// upstream's `getDesktopBootstrapCredential` and `primary/target.ts` read it: the `"primary"`
/// entry of `desktopBridge.getLocalEnvironmentBootstraps()`, its `httpBaseUrl` and its
/// `bootstrapToken` (a bootstrap credential, exchanged like a pairing token).
#[cfg(target_arch = "wasm32")]
fn desktop_bridge_config(window: &web_sys::Window) -> Option<RuntimeConfig> {
    use js_sys::{Array, Function, Reflect};
    use wasm_bindgen::{JsCast, JsValue};
    let get = |obj: &JsValue, key: &str| Reflect::get(obj, &JsValue::from_str(key)).ok();
    let bridge = get(window, "desktopBridge").filter(|b| b.is_object())?;
    let bootstraps: Function = get(&bridge, "getLocalEnvironmentBootstraps")?.dyn_into().ok()?;
    let entries: Array = bootstraps.call0(&bridge).ok()?.dyn_into().ok()?;
    let primary = entries
        .iter()
        .find(|entry| get(entry, "id").and_then(|id| id.as_string()).as_deref() == Some("primary"))?;
    let base_url = get(&primary, "httpBaseUrl")?.as_string()?;
    let token = get(&primary, "bootstrapToken").and_then(|t| t.as_string());
    Some(RuntimeConfig::new(base_url, auth_from(None, token)))
}

pub fn poll(s: &mut AppState, _now: f64, tx: &mut Tx) -> bool {
    let mut dirty = ensure_live_handle(s);
    dirty |= apply_system_theme(s);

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
                    s.model.git_status = None;
                    handle.select_thread(Some(id.clone()));
                }
                s.route = Route::Thread(id);
            }
            Intent::OpenSettings => s.route = Route::Settings { page: "General" },
            Intent::CloseSettings => s.route = Route::Home,
            Intent::ToggleSidebar => s.sidebar_open = !s.sidebar_open,
            Intent::ToggleRightPanel => set_right_panel_open(s, !s.right_panel_open),
            Intent::SetTheme(mode) => set_theme(s, mode),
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
                set_right_panel_open(s, true);
            }
            Intent::CloseDiff => set_right_panel_open(s, false),
            Intent::ToggleThreadPanel {
                thread,
                presentation,
            } => s.update_thread_panel(&thread, |v| v.set(presentation, !v.open(presentation))),
            Intent::SetThreadPanelOpen {
                thread,
                presentation,
                open,
            } => s.update_thread_panel(&thread, |v| v.set(presentation, open)),
            // TODO(intents): the thread details card's actions need RPCs rt3c doesn't send yet
            // (`shell.openInEditor`, the project script editor and `terminal.*`, the git publish
            // dialog and `vcs.*`, the branch-range changes surface). Upstream runs them; here
            // they do nothing.
            Intent::OpenInEditor { .. }
            | Intent::AddProjectScript { .. }
            | Intent::RunProjectScript { .. }
            | Intent::RunGitQuickAction { .. }
            | Intent::OpenChanges(_) => {}
            Intent::SelectDiffTurn(turn) => s.diff = t3_kernel::DiffSelection { turn, file: None },
            Intent::SelectDiffFile(file) => s.diff.file = file,
            Intent::SetSidebarSearch(query) => {
                if let Some(handle) = live_handle(s) {
                    handle.search_threads(query.clone());
                }
                s.sidebar_search = query;
            }
            intent @ (Intent::PinThread { .. }
            | Intent::UnpinThread(_)
            | Intent::SettleThread(_)
            | Intent::UnsettleThread(_)
            | Intent::SnoozeThread { .. }
            | Intent::UnsnoozeThread(_)
            | Intent::RenameThread { .. }
            | Intent::RegenerateThreadTitle(_)
            | Intent::MarkThreadUnread(_)
            | Intent::ArchiveThread(_)
            | Intent::DeleteThread(_)
            | Intent::ReorderPinnedThread { .. }
            | Intent::ReorderActiveThread { .. }
            | Intent::CopyThreadPath(_)
            | Intent::CopyThreadBranch(_)
            | Intent::CopyThreadReference(_)
            | Intent::CopyThreadId(_)) => run_thread_action(s, intent, tx),
        }
    }
    true
}

fn live_handle(s: &AppState) -> Option<&RuntimeHandle> {
    s.slots.get::<LiveSlot>().and_then(|slot| slot.handle.as_ref())
}

/// A thread action: shown in the model at once where upstream does, then sent to the server,
/// or copied. Archiving or deleting the open thread leaves it for Home (upstream opens a new
/// thread draft in its project after archiving, and the next thread after deleting).
fn run_thread_action(s: &mut AppState, intent: Intent, tx: &mut Tx) {
    match t3_kernel::apply_thread_action(&mut s.model, intent) {
        ThreadActionOutcome::Ignored => {}
        ThreadActionOutcome::Copy(text) => tx.copy(text),
        ThreadActionOutcome::Send(intent) => {
            if let Intent::ArchiveThread(id) | Intent::DeleteThread(id) = &intent
                && s.selected_thread() == Some(id)
            {
                s.route = Route::Home;
                if let Some(handle) = live_handle(s) {
                    handle.select_thread(None);
                }
            }
            if let Some(handle) = live_handle(s) {
                handle.send_intent(intent);
            }
        }
    }
}

/// Opens or closes the right panel. Upstream's `updateThread` also moves the selected thread's
/// details card between presentations: opening the panel closes its popover card, and closing
/// the panel reopens the card inline when only the popover had it open.
fn set_right_panel_open(s: &mut AppState, open: bool) {
    if s.right_panel_open == open {
        return;
    }
    s.right_panel_open = open;
    if let Some(thread) = s.selected_thread().cloned() {
        s.update_thread_panel(&thread, |v| {
            if open {
                v.popover_open = false;
            } else if v.popover_open && !v.inline_open {
                v.inline_open = true;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// The start state with a counting waker, as `init` and `setup` leave it.
    fn started(dark: bool) -> (AppState, Arc<AtomicUsize>) {
        let mut s = AppState {
            dark,
            ..AppState::default()
        };
        init_theme(&mut s);
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = wakes.clone();
        s.slots.get_mut::<SystemTheme>().waker = Some(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));
        (s, wakes)
    }

    /// One Rune frame: `poll` first, then the view reading `Cx::system_dark`.
    fn frame(s: &mut AppState, system_dark: bool) -> bool {
        let dirty = apply_system_theme(s);
        observe_system_dark(s, system_dark);
        dirty
    }

    #[test]
    fn system_follows_the_os_both_ways_while_running() {
        let (mut s, wakes) = started(true);
        assert_eq!(s.theme, ThemeMode::System);
        // A dark OS: nothing to change, nothing woken.
        assert!(!frame(&mut s, true));
        assert_eq!(wakes.load(Ordering::SeqCst), 0);
        // The OS turns light: the view sees it and wakes; the next poll switches the palette.
        assert!(!frame(&mut s, false));
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert!(frame(&mut s, false));
        assert!(!s.dark);
        // Idle: further frames change nothing and wake nothing.
        assert!(!frame(&mut s, false));
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        // And back to dark.
        frame(&mut s, true);
        assert!(frame(&mut s, true));
        assert!(s.dark);
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn light_and_dark_force_the_palette_and_system_takes_the_os_again() {
        let (mut s, wakes) = started(true);
        frame(&mut s, false);
        frame(&mut s, false);
        assert!(!s.dark);
        set_theme(&mut s, ThemeMode::Dark);
        assert!(s.dark);
        // The OS flipping under a forced mode changes nothing.
        frame(&mut s, true);
        frame(&mut s, false);
        assert!(!frame(&mut s, false));
        assert!(s.dark);
        set_theme(&mut s, ThemeMode::Light);
        frame(&mut s, true);
        assert!(!frame(&mut s, true));
        assert!(!s.dark);
        // Picking System again takes the OS appearance at once.
        set_theme(&mut s, ThemeMode::System);
        assert!(s.dark);
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_scene_that_sets_the_palette_keeps_it() {
        // `--scene light` sets `s.dark = false` after `init`, under the default System mode.
        let (mut s, wakes) = started(true);
        s.dark = false;
        frame(&mut s, true);
        assert!(!frame(&mut s, true));
        assert!(!s.dark);
        assert_eq!(wakes.load(Ordering::SeqCst), 0);
    }
}
