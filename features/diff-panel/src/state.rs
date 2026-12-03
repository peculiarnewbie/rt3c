//! The diff panel's view state and the bridge from the kernel's parsed turn patch to rune-kit's
//! diff view: the selected turn's files become one unified patch, which `rune_kit::diff::parse`
//! reads back into the `FileDiff`s the view draws. Upstream:
//! `apps/web/src/components/DiffPanel.tsx` (the turn selection and collapsed-file bookkeeping)
//! and `packages/contracts/src/settings.ts`'s default client settings.

use std::collections::HashSet;

use rune::Tx;
use rune_kit::diff::{DiffMode, DiffState, parse};
use t3_kernel::{AppState, DiffFile, DiffHunk, FileChange, RunId, TurnDiff, TurnPatch};

/// The turn picker's phase: closed, its first list open, or the Turn submenu open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TurnMenu {
    #[default]
    Closed,
    Open,
    Turns,
}

/// UI state only the diff panel uses. Upstream keeps the same choices in client settings
/// (`DiffPanel.tsx`): `diffLayout: "stacked"`, `wordWrap: true` and `diffFilesCollapsed: true`
/// for a new user, plus the menu's open state.
pub struct DiffPanelState {
    /// The files the diff view holds.
    pub diff: DiffState,
    /// The turn those files belong to.
    pub turn: Option<RunId>,
    /// A fingerprint of that turn's patch, so a changed patch rebuilds the view.
    pub revision: String,
    /// Stacked (unified) or split.
    pub mode: DiffMode,
    pub wrap: bool,
    /// Files the user collapsed, by `(run, path)`; upstream keeps them per scope key.
    pub collapsed: HashSet<(String, String)>,
    /// Turns whose first render has happened: their files start collapsed once.
    pub seen_runs: HashSet<String>,
    /// Scenes that want the first turn expanded; the app's default is upstream's collapsed.
    pub start_expanded: bool,
    pub turn_menu: TurnMenu,
}

impl Default for DiffPanelState {
    fn default() -> Self {
        DiffPanelState {
            diff: DiffState::default(),
            turn: None,
            revision: String::new(),
            mode: DiffMode::Unified,
            wrap: true,
            collapsed: HashSet::new(),
            seen_runs: HashSet::new(),
            start_expanded: false,
            turn_menu: TurnMenu::Closed,
        }
    }
}

impl DiffPanelState {
    pub fn all_collapsed(&self) -> bool {
        let n = self.diff.files().len();
        n > 0 && (0..n).all(|i| self.diff.collapsed(i))
    }
}

/// The turn the panel shows: the selection, or the latest when it is `None` or stale.
pub fn selected_turn(s: &AppState) -> Option<&TurnDiff> {
    let latest = s.model.turn_diffs.first()?;
    match &s.diff.turn {
        Some(run) => s.model.turn_diff(run).or(Some(latest)),
        None => Some(latest),
    }
}

/// A cheap fingerprint of a patch: a new version means the diff view rebuilds.
pub(crate) fn revision(turn: &TurnDiff) -> String {
    match &turn.patch {
        TurnPatch::Loading => "loading".into(),
        TurnPatch::Failed(message) => format!("failed:{message}"),
        TurnPatch::Loaded { files, truncated } => {
            let mut key = format!("loaded:{}:{truncated}", files.len());
            for file in files {
                key.push_str(&format!(
                    "|{}:{}:{}-{}{}",
                    file.path,
                    file.hunks.len(),
                    file.additions,
                    file.deletions,
                    if file.binary { "b" } else { "" }
                ));
            }
            key
        }
    }
}

/// Rebuilds the diff view for the selected turn when it or its patch changed. Mounted on the
/// body's root (and on the loading body when the feature first opens), so the rebuild lands in
/// the same frame the turn's data is first drawn.
pub fn sync(s: &mut AppState, tx: &mut Tx) {
    let Some(turn) = selected_turn(s).cloned() else {
        let _ = s.slots.get_mut::<DiffPanelState>();
        return;
    };
    let files = turn.patch.files().to_vec();
    let revision = revision(&turn);
    let run = turn.run.0.clone();
    let parsed = parse(&patch_text(&files));
    let reveal = s.diff.file.clone();

    let st = s.slots.get_mut::<DiffPanelState>();
    let changed = st.turn.as_ref() != Some(&turn.run) || st.revision != revision;
    if changed {
        st.diff.set_files(parsed);
        st.turn = Some(turn.run.clone());
        st.revision = revision;
        // Upstream starts a new user's diff with every file collapsed; a scene can ask for
        // expanded instead. A turn that is still loading marks nothing seen, so its files start
        // collapsed when the patch arrives.
        if !st.diff.files().is_empty() && st.seen_runs.insert(run.clone()) && !st.start_expanded {
            for i in 0..st.diff.files().len() {
                if let Some(path) = st.diff.files().get(i).map(|f| f.path().to_string()) {
                    st.collapsed.insert((run.clone(), path));
                }
            }
        }
        let paths: Vec<String> = st
            .diff
            .files()
            .iter()
            .map(|f| f.path().to_string())
            .collect();
        for (i, path) in paths.iter().enumerate() {
            st.diff
                .set_collapsed(i, st.collapsed.contains(&(run.clone(), path.clone())));
        }
    }
    st.diff.set_mode(st.mode);
    st.diff.set_wrap(st.wrap);

    if let Some(path) = reveal
        && let Some(i) = st.diff.file_index(&path)
    {
        st.diff.set_collapsed(i, false);
        st.collapsed.remove(&(run, path));
        st.diff.scroll_to_file(i, tx);
    }
}

/// One file header's press: collapse or expand that file.
pub fn toggle_file(s: &mut AppState, file: usize) {
    let st = s.slots.get_mut::<DiffPanelState>();
    let Some(path) = st.diff.files().get(file).map(|f| f.path().to_string()) else {
        return;
    };
    let collapsed = !st.diff.collapsed(file);
    st.diff.set_collapsed(file, collapsed);
    let run = st.turn.clone().map(|r| r.0).unwrap_or_default();
    if collapsed {
        st.collapsed.insert((run, path));
    } else {
        st.collapsed.remove(&(run, path));
    }
}

/// The header's collapse-all/expand-all control.
pub fn toggle_all_files(s: &mut AppState) {
    let st = s.slots.get_mut::<DiffPanelState>();
    let collapse = !st.all_collapsed();
    let run = st.turn.clone().map(|r| r.0).unwrap_or_default();
    let paths: Vec<String> = st
        .diff
        .files()
        .iter()
        .map(|f| f.path().to_string())
        .collect();
    for (i, path) in paths.iter().enumerate() {
        st.diff.set_collapsed(i, collapse);
        if collapse {
            st.collapsed.insert((run.clone(), path.clone()));
        } else {
            st.collapsed.remove(&(run.clone(), path.clone()));
        }
    }
}

pub fn set_mode(s: &mut AppState, mode: DiffMode) {
    let st = s.slots.get_mut::<DiffPanelState>();
    st.mode = mode;
    st.diff.set_mode(mode);
}

pub fn toggle_wrap(s: &mut AppState) {
    let st = s.slots.get_mut::<DiffPanelState>();
    st.wrap = !st.wrap;
    let wrap = st.wrap;
    st.diff.set_wrap(wrap);
}

fn hunk_header(hunk: &DiffHunk) -> String {
    let mut line = format!(
        "@@ -{},{} +{},{} @@",
        hunk.old_start, hunk.old_count, hunk.new_start, hunk.new_count
    );
    if !hunk.context.is_empty() {
        line.push(' ');
        line.push_str(&hunk.context);
    }
    line
}

/// The kernel's files as one unified patch, for rune-kit's parser.
fn patch_text(files: &[DiffFile]) -> String {
    let mut out = String::new();
    for file in files {
        let old = file.old_path.as_deref().unwrap_or(&file.path);
        out.push_str(&format!("diff --git a/{old} b/{}\n", file.path));
        match file.change {
            FileChange::Added => out.push_str("new file mode 100644\n"),
            FileChange::Deleted => out.push_str("deleted file mode 100644\n"),
            FileChange::Renamed => {
                out.push_str(&format!("rename from {old}\nrename to {}\n", file.path));
            }
            FileChange::Modified => {}
        }
        if file.binary {
            out.push_str(&format!(
                "Binary files a/{old} and b/{} differ\n",
                file.path
            ));
            continue;
        }
        let from = if file.change == FileChange::Added {
            "/dev/null".to_string()
        } else {
            format!("a/{old}")
        };
        let to = if file.change == FileChange::Deleted {
            "/dev/null".to_string()
        } else {
            format!("b/{}", file.path)
        };
        out.push_str(&format!("--- {from}\n+++ {to}\n"));
        for hunk in &file.hunks {
            out.push_str(&hunk_header(hunk));
            out.push('\n');
            for line in &hunk.lines {
                out.push(match line.kind {
                    t3_kernel::DiffLineKind::Context => ' ',
                    t3_kernel::DiffLineKind::Added => '+',
                    t3_kernel::DiffLineKind::Removed => '-',
                });
                out.push_str(&line.text);
                out.push('\n');
                if line.no_newline {
                    out.push_str("\\ No newline at end of file\n");
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_kit::diff::FileStatus;

    /// The fixture's parsed turn survives the trip through a git patch and rune-kit's parser:
    /// every path, change kind and line count is the same, and line numbers keep their places.
    #[test]
    fn fixture_turn_round_trips() {
        let diffs = t3_kernel::fixture::turn_diffs();
        let TurnPatch::Loaded { files, .. } = &diffs[0].patch else {
            panic!("turn 3 is loaded");
        };
        let parsed = parse(&patch_text(files));
        assert_eq!(parsed.len(), files.len());
        for (a, b) in files.iter().zip(&parsed) {
            assert_eq!(a.path, b.path());
            assert_eq!(a.additions as usize, b.additions());
            assert_eq!(a.deletions as usize, b.deletions());
            assert_eq!(a.hunks.len(), b.hunks.len());
            assert_eq!(
                b.status,
                match a.change {
                    FileChange::Added => FileStatus::Added,
                    FileChange::Deleted => FileStatus::Deleted,
                    FileChange::Renamed => FileStatus::Renamed,
                    FileChange::Modified => FileStatus::Modified,
                }
            );
        }
        let renamed = parsed
            .iter()
            .find(|f| f.status == FileStatus::Renamed)
            .expect("the fixture renames a file");
        assert_eq!(
            renamed.old_path.as_deref(),
            Some("test/fixtures/users.json")
        );
        let test = parsed
            .iter()
            .find(|f| f.path() == "src/login.test.ts")
            .expect("the fixture tests login");
        assert_eq!(test.hunks[0].new_start, 1);
        assert_eq!(test.hunks[1].new_start, 24);
    }
}
