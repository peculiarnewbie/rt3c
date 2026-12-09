//! rt3c's app: the shell that lays out regions, fills them from `features/*`, and runs intents.

mod features_gen;
mod intents;
mod keybindings;
mod shell;

use rune::{App, AppSpec};
use t3_kernel::{AppState, Feature};

pub(crate) fn features() -> &'static [Feature] {
    t3_kernel::registry()
}

/// The start state. The theme is upstream's default for a new user, `"system"`; the first
/// frame's `poll` swaps `dark` for the OS appearance before anything draws
/// (see `intents::SystemTheme`).
fn init() -> AppState {
    let mut s = AppState {
        model: t3_kernel::fixture::sample_model(),
        route: t3_kernel::Route::Thread(t3_kernel::ThreadId("t-1".into())),
        theme: t3_kernel::ThemeMode::System,
        dark: true,
        sidebar_open: true,
        ..AppState::default()
    };
    intents::init_theme(&mut s);
    s
}

/// Scenes for `--snap --scene <name>`: the shell's own, then every feature's.
fn scenes() -> &'static [(&'static str, fn(&mut AppState))] {
    let mut all: Vec<(&'static str, fn(&mut AppState))> = vec![
        ("light", |s| s.dark = false),
        ("home", |s| s.route = t3_kernel::Route::Home),
        ("no-sidebar", |s| s.sidebar_open = false),
        ("ui-gallery", |s| s.route = t3_kernel::Route::Gallery),
        ("ui-gallery-light", |s| {
            s.route = t3_kernel::Route::Gallery;
            s.dark = false;
        }),
    ];
    all.extend(features_gen::scenes());
    Box::leak(all.into_boxed_slice())
}

pub fn app() -> App<AppState> {
    t3_kernel::install_registry(features_gen::features());
    App::new(AppSpec {
        scenes: scenes(),
        setup: Some(intents::setup),
        poll: Some(intents::poll),
        fonts: t3_ui::FONTS,
        families: t3_ui::FAMILIES,
        ..AppSpec::new("T3 Code", (1280.0, 800.0), init, shell::view)
    })
    .on_key_capture(keybindings::capture)
}
