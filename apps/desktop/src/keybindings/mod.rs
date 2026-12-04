//! Window-wide shortcuts: upstream's default keybindings (`defaults`), resolved per key press
//! the way upstream's web app does (`rules`), then run by `commands` when rt3c can do what the
//! command does. A resolved command rt3c can't run yet leaves the key alone.
//!
//! The `when` context. Upstream reads it from the DOM and its stores; rt3c fills what it has:
//!
//! | identifier         | rt3c                                                           |
//! | ------------------ | -------------------------------------------------------------- |
//! | `terminalFocus`, `terminalOpen`, `previewFocus`, `previewOpen` | always false: no terminal or preview |
//! | `editableFocus`    | `Tx::text_focused` (a text field that takes typing)            |
//! | `composerFocus`    | focus within the composer's prompt field (`composer/input`)    |
//! | `modelPickerOpen`  | the composer's model picker is open                            |
//! | `rightPanelOpen`   | the right panel is open on a thread                            |
//! | `turnRunning`      | the selected thread is running or preparing                    |
//! | `isMac`            | Rune's `KeyPlatform::current()`                                |
//! | `isDesktop`/`isWeb`| native build / wasm32 build                                    |
//! | `draftThreadRoute`, `usagePageOpen` | always false: rt3c has neither route         |

mod commands;
mod defaults;
mod rules;

use rune::{Key, KeyEvent, KeyPlatform, Tx};
use t3_kernel::{AppState, ThreadStatus};

/// `App::on_key_capture`: resolve the press against the defaults and run the command.
pub fn capture(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    // A focused text field types and edits with bare keys; only chords with a modifier other
    // than Shift reach the keymap then (upstream binds no bare key outside the Usage page).
    if tx.text_focused() && field_consumes(ev) {
        return false;
    }
    let cx = context(s, tx);
    let Some(command) = rules::resolve(rules::defaults(), &cx, |chord| chord.matches_tx(ev, tx))
    else {
        return false;
    };
    commands::run(s, command, tx.key_repeat())
}

/// Whether a focused text field takes this key itself: typing or editing without Cmd, Ctrl,
/// Alt or the logo key.
fn field_consumes(ev: &KeyEvent) -> bool {
    let m = ev.mods;
    let modified = m.cmd || m.ctrl || m.alt || m.logo;
    !modified
        && matches!(
            ev.key,
            Key::Text(_)
                | Key::Enter
                | Key::Backspace
                | Key::Delete
                | Key::Left
                | Key::Right
                | Key::Up
                | Key::Down
                | Key::Home
                | Key::End
                | Key::Tab
        )
}

fn context(s: &AppState, tx: &Tx) -> rules::Context {
    let thread = s.selected_thread().and_then(|id| s.model.thread(id));
    rules::Context {
        is_web: cfg!(target_arch = "wasm32"),
        is_desktop: !cfg!(target_arch = "wasm32"),
        is_mac: KeyPlatform::current() == KeyPlatform::Mac,
        editable_focus: tx.text_focused(),
        composer_focus: tx.focus_within("composer/input"),
        model_picker_open: t3_feature_composer::model_picker_open(s),
        right_panel_open: s.right_panel_open && thread.is_some(),
        turn_running: thread.is_some_and(|thread| {
            matches!(thread.status, ThreadStatus::Running | ThreadStatus::Preparing)
        }),
        ..rules::Context::default()
    }
}
