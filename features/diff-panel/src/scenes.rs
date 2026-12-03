//! Starting states for snapshots: the fixture work thread with its newest turn, the expanded
//! and split layouts, a loading turn, a failed patch, no net changes and light. Upstream:
//! `apps/web/src/components/DiffPanel.tsx`'s empty, loading and failed branches.

use rune_kit::diff::DiffMode;
use t3_kernel::{AppState, DiffSelection, RunId, TurnPatch, fixture};

use crate::state::{DiffPanelState, TurnMenu};

fn open(s: &mut AppState) {
    fixture::open_thread(s, fixture::WORK_THREAD);
    s.diff = DiffSelection::default();
    s.right_panel_open = true;
}

/// Upstream's defaults for a new user: every file collapsed, stacked layout, wrapping on.
pub fn default(s: &mut AppState) {
    open(s);
}

/// The first turn with every file expanded, in the default stacked layout.
pub fn unified(s: &mut AppState) {
    open(s);
    s.slots.get_mut::<DiffPanelState>().start_expanded = true;
}

pub fn split(s: &mut AppState) {
    unified(s);
    s.slots.get_mut::<DiffPanelState>().mode = DiffMode::Split;
}

/// Turn 1 is still being fetched.
pub fn loading(s: &mut AppState) {
    open(s);
    s.diff.turn = Some(RunId("r-1".into()));
}

/// The latest turn's patch could not be read.
pub fn failed(s: &mut AppState) {
    open(s);
    s.model.turn_diffs[0].patch = TurnPatch::Failed("Could not load the checkpoint diff.".into());
}

/// A loaded patch with no files: upstream's "No net changes in this selection."
pub fn no_changes(s: &mut AppState) {
    open(s);
    s.model.turn_diffs[0].patch = TurnPatch::Loaded {
        files: Vec::new(),
        truncated: false,
    };
}

/// The server cut the patch at its size limit.
pub fn truncated(s: &mut AppState) {
    open(s);
    if let TurnPatch::Loaded { truncated, .. } = &mut s.model.turn_diffs[0].patch {
        *truncated = true;
    }
}

pub fn no_turns(s: &mut AppState) {
    open(s);
    s.model.turn_diffs.clear();
}

/// A file revealed from elsewhere (a chat diff link): its file opens and scrolls into view.
pub fn reveal_file(s: &mut AppState) {
    open(s);
    s.diff.file = Some("src/login.test.ts".into());
}

pub fn light(s: &mut AppState) {
    unified(s);
    s.dark = false;
}

/// The scope menu open: "Latest turn", the flattened Turn submenu with each turn's time.
pub fn turn_menu(s: &mut AppState) {
    unified(s);
    let st = s.slots.get_mut::<DiffPanelState>();
    st.turn_menu = TurnMenu::Turns;
}
