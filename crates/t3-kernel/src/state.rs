use crate::{Intent, Model, RunId, Slots, ThreadId};

/// What a feature's `view` returns: an element tree for its region.
pub type View = rune::El;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Route {
    /// No thread selected: the empty "start a thread" screen.
    #[default]
    Home,
    Thread(ThreadId),
    Settings {
        page: &'static str,
    },
    /// Every t3-ui primitive's story, for snapshots (`--scene ui-gallery`).
    Gallery,
}

/// What the diff panel shows: a turn of the selected thread and, optionally, one of its files.
/// The shell sets it from [`Intent::OpenDiff`], [`Intent::SelectDiffTurn`] and
/// [`Intent::SelectDiffFile`]; features read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiffSelection {
    /// `None`: the latest turn (`Model::turn_diffs[0]`).
    pub turn: Option<RunId>,
    /// The file to scroll to, by [`crate::DiffFile::path`].
    pub file: Option<String>,
}

/// The user's theme mode (Settings → Appearance). `System` follows the OS appearance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

/// The single Rune state type of the app.
#[derive(Default)]
pub struct AppState {
    pub model: Model,
    pub route: Route,
    /// Whether the dark palette is in use; follows `theme`. Features read this, never write it.
    pub dark: bool,
    /// The chosen theme mode; change it with [`Intent::SetTheme`].
    pub theme: ThemeMode,
    pub sidebar_open: bool,
    pub right_panel_open: bool,
    /// The diff panel's turn and file.
    pub diff: DiffSelection,
    /// Each thread's details card visibility, for threads the user has toggled (upstream
    /// `threadPanelVisibilityByThreadKey`); read it with [`AppState::thread_panel`] and change it
    /// with [`Intent::ToggleThreadPanel`] / [`Intent::SetThreadPanelOpen`].
    pub thread_panels: std::collections::HashMap<ThreadId, crate::ThreadPanelVisibility>,
    /// The sidebar search field's text (upstream `threadSearchQuery`); set it with
    /// [`Intent::SetSidebarSearch`]. Searching while [`crate::is_searching`]; list
    /// [`crate::search_sidebar_threads`] with [`AppState::sidebar_search_content_matches`].
    pub sidebar_search: String,
    pub slots: Slots,
    /// Intents queued by handlers this frame; the app runtime drains them in `poll`.
    pub intents: Vec<Intent>,
}

impl AppState {
    pub fn send(&mut self, intent: Intent) {
        self.intents.push(intent);
    }

    /// The server's message matches for the current sidebar search, or none while they are for
    /// an older query (or none arrived).
    pub fn sidebar_search_content_matches(&self) -> &[ThreadId] {
        match &self.model.thread_search {
            Some(found) if found.query == self.sidebar_search.trim() => &found.threads,
            _ => &[],
        }
    }

    pub fn selected_thread(&self) -> Option<&ThreadId> {
        match &self.route {
            Route::Thread(id) => Some(id),
            _ => None,
        }
    }
}
