//! Settings → Keybindings. Upstream at `UPSTREAM`:
//! `apps/web/src/components/settings/KeybindingsSettings.tsx`,
//! `KeybindingsSettings.logic.ts`, `apps/web/src/keybindings.ts` and the defaults in
//! `packages/shared/src/keybindings.ts`.
//!
//! This ports the read-only list a new user sees: the search field, the default bindings grouped
//! like the web app (Navigation, Threads, Composer, Terminal, Preview & diff, Appearance,
//! Project scripts, Other), each row's command label, chord and `when` condition. Adding and
//! editing bindings, recording chords, conflict badges, source badges and the
//! `keybindings.json` actions need settings writes and a keybinding store that `t3-kernel` does
//! not have yet; they are listed under "still differs" in the card's report.

mod data;
mod icons;
mod logic;
mod page;

use rune::{Cx, TextEdit};
use t3_kernel::{AppState, Feature, Region, Route, View};

pub const FEATURES: &[Feature] = &[Feature {
    id: "settings-keybindings",
    // The settings shell lists a page by its `Region::SettingsPage` title; "Keybindings" is the
    // existing nav row in `features/settings-shell/src/nav.rs`.
    region: Region::SettingsPage {
        title: "Keybindings",
    },
    order: 0,
    view,
}];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    // The app's starting state with every default binding listed.
    ("settings-keybindings-default", open),
    // A search that matches command labels in the Threads group.
    ("settings-keybindings-search", |s| {
        open(s);
        search(s, "chat");
    }),
    // A search that matches no command, chord or condition.
    ("settings-keybindings-no-results", |s| {
        open(s);
        search(s, "zzzz");
    }),
    // The same page in the light palette.
    ("settings-keybindings-light", |s| {
        open(s);
        s.dark = false;
    }),
];

/// UI state only this feature uses: the search field's text. Upstream keeps it in React state.
#[derive(Default)]
pub struct KeybindingsState {
    pub search: TextEdit,
}

impl KeybindingsState {
    pub fn set_query(&mut self, query: &str) {
        self.search = TextEdit::new(query);
    }
}

fn open(s: &mut AppState) {
    s.route = Route::Settings {
        page: "Keybindings",
    };
}

fn search(s: &mut AppState, query: &str) {
    s.slots.get_mut::<KeybindingsState>().set_query(query);
}

fn view(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    Some(page::view(s))
}
