//! The sidebar's own chrome around the thread list. Upstream:
//! `apps/web/src/components/sidebar/SidebarChrome.tsx`,
//! `apps/web/src/components/sidebar/SidebarThreadHeader.tsx`,
//! `apps/web/src/components/T3Wordmark.tsx` and `apps/web/src/components/ui/sidebar.tsx` at
//! `UPSTREAM`.
//!
//! Upstream renders the brand header, the scrollable thread list (`SidebarContent`) and the
//! utility footer as siblings in one flex column. `features/sidebar` owns the list, so this
//! feature draws the pieces around it: a header at order -10 (the sidebar toggle, brand row and
//! the search / projects / new-thread row) and a footer at a high order (the settings and
//! utility icons). The open-state toggle lives here; `features/chat-header` draws the same
//! `SidebarControl` over the main pane when the sidebar is closed.
//! The footer is pinned to the bottom of the region; its opaque surface hides rows that would
//! scroll under it, which is what upstream's list viewport does by ending above it.
//!
//! The search field holds what is typed and clears on its X button or Escape, as upstream's
//! does. Upstream also filters the thread list and shows its search results below this row;
//! that lives in `Sidebar.tsx`, which this card cannot change, so the list does not react yet.
//! The Projects button shows upstream's folder fallback: `Project` has no favicon data and the
//! scope menu filters the list, so the menu is not built here.

mod footer;
mod header;
mod icons;

use rune::TextEdit;
use t3_kernel::{AppState, Feature, Project, ProjectId, Region, ThreadStatus};

pub const FEATURES: &[Feature] = &[
    Feature {
        id: "sidebar-chrome",
        region: Region::Sidebar,
        order: -10,
        view: header::view,
    },
    Feature {
        id: "sidebar-chrome-footer",
        region: Region::Sidebar,
        order: 10,
        view: footer::view,
    },
];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("sidebar-chrome-default", |_| {}),
    // The header's sidebar toggle, left of the brand at the window control inset.
    ("sidebar-header-default", |_| {}),
    // Closed: the sidebar (and its header) is gone; the chat header carries the reopen toggle.
    ("sidebar-header-closed", |s| s.sidebar_open = false),
    // Closed on Home: the toggle still floats over the no-active-thread page header.
    ("sidebar-header-closed-home", |s| {
        s.sidebar_open = false;
        s.route = t3_kernel::Route::Home;
    }),
    ("sidebar-header-light", |s| s.dark = false),
    // No projects: upstream hides the Projects button and disables New thread.
    ("sidebar-chrome-empty", empty),
    // A search in progress: the X button appears beside the field.
    ("sidebar-chrome-search", |s| set_search(s, "flaky login")),
    // A query longer than the field scrolls while typing and truncates when it loses focus.
    ("sidebar-chrome-long-text", long_text),
    // Enough projects to run under the footer, which stays pinned over them.
    ("sidebar-chrome-many-items", many_items),
    // The chrome stays put when no thread is open.
    ("sidebar-chrome-no-selection", no_selection),
];

/// UI state only this feature uses. `TextEdit` is Rune's field model; the search text is
/// content the user typed, not server data, so it lives here rather than in `Model`.
#[derive(Default)]
pub struct ChromeState {
    pub search: TextEdit,
}

impl ChromeState {
    fn is_searching(&self) -> bool {
        !self.search.text.trim().is_empty()
    }
}

fn set_search(s: &mut AppState, text: &str) {
    let state = s.slots.get_mut::<ChromeState>();
    state.search = TextEdit::new(text);
}

fn empty(s: &mut AppState) {
    s.model.projects.clear();
    s.model.threads.clear();
    if s.selected_thread().is_some() {
        s.route = t3_kernel::Route::Home;
    }
}

fn long_text(s: &mut AppState) {
    set_search(
        s,
        "the intermittent sign-in hydration failure on Safari and in the embedded webview",
    );
}

fn no_selection(s: &mut AppState) {
    s.route = t3_kernel::Route::Home;
}

fn many_items(s: &mut AppState) {
    for i in 0..14 {
        let project = Project {
            id: ProjectId(format!("p-many-{i}")),
            name: format!("acme-service-{i:02}"),
            path: format!("~/code/acme-service-{i:02}"),
        };
        s.model.projects.push(project.clone());
        for j in 0..4 {
            s.model.threads.push(t3_kernel::fixture::thread(
                &format!("t-many-{i}-{j}"),
                &project.id.0,
                &format!("Investigate the report from service {i:02}, run {j}"),
                ThreadStatus::Idle,
                (i * 4 + j) as i64,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `isSearchingThreads = threadSearchQuery.trim().length > 0` in `Sidebar.tsx`.
    #[test]
    fn whitespace_alone_is_not_searching() {
        let mut state = ChromeState::default();
        assert!(!state.is_searching());
        state.search = TextEdit::new("   ");
        assert!(!state.is_searching());
        state.search = TextEdit::new(" flaky ");
        assert!(state.is_searching());
    }
}
