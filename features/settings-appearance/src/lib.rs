//! Settings → Appearance. Upstream at `UPSTREAM`:
//! `apps/web/src/components/settings/AppearanceSettingsPanel.tsx`,
//! `ThemeSettings.tsx` (`ThemeLibrary`) and `ThemePreviewCircles.tsx` / `ThemeWireframe.tsx`.
//!
//! This ports the library a new user sees: the `Color scheme` mode tiles and the built-in theme
//! cards. Custom themes, the import dialog, the theme editor, theme selection and the
//! `Interface` settings rows need a settings store that `t3-kernel` does not have yet; they are
//! listed under "still differs" in the card's report rather than drawn inert.

mod page;
mod theme_library;

use rune::Cx;
use t3_kernel::{AppState, Feature, Region, Route, ThemeMode, View};

pub const FEATURES: &[Feature] = &[Feature {
    id: "settings-appearance",
    // The settings shell lists a page by its `Region::SettingsPage` title; "Appearance" is the
    // existing nav row in `features/settings-shell/src/nav.rs`.
    region: Region::SettingsPage { title: "Appearance" },
    order: 0,
    view,
}];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    // The app's starting state: theme mode System, dark palette.
    ("settings-appearance-default", |s| open(s)),
    // System in the light palette, the other half of the default view.
    ("settings-appearance-system-light", |s| {
        open(s);
        s.theme = ThemeMode::System;
        s.dark = false;
    }),
    // Each explicit mode selected, shown in the appearance it resolves to.
    ("settings-appearance-light", |s| {
        open(s);
        s.theme = ThemeMode::Light;
        s.dark = false;
    }),
    ("settings-appearance-dark", |s| {
        open(s);
        s.theme = ThemeMode::Dark;
        s.dark = true;
    }),
];

fn open(s: &mut AppState) {
    s.route = Route::Settings { page: "Appearance" };
}

fn view(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    Some(page::view(s))
}
