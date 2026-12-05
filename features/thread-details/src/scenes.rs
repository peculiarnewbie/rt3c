//! Starting states for `--snap` beyond the default.

use t3_kernel::{
    AppState, GitStatus, LineTotals, PrState, ProjectId, ProjectScript, Thread, ThreadId,
    ThreadPanelPresentation,
};

fn selected(s: &mut AppState) -> &mut Thread {
    let id = s.selected_thread().cloned().expect("scene opens a thread");
    s.model
        .threads
        .iter_mut()
        .find(|t| t.id == id)
        .expect("the selected thread is in the fixture")
}

fn selected_id(s: &AppState) -> ThreadId {
    s.selected_thread().cloned().expect("scene opens a thread")
}

/// The header toggle closed the inline card.
pub fn hidden(s: &mut AppState) {
    let id = selected_id(s);
    s.update_thread_panel(&id, |v| v.inline_open = false);
}

/// The right panel takes the room the inline card needs; the popover is open.
pub fn popover(s: &mut AppState) {
    s.right_panel_open = true;
    let id = selected_id(s);
    s.update_thread_panel(&id, |v| v.set(ThreadPanelPresentation::Popover, true));
}

/// A worktree thread with a test script, uncommitted changes and a branch ahead of its upstream.
pub fn busy(s: &mut AppState) {
    let t = selected(s);
    t.worktree_path = Some("~/.t3/worktrees/acme-web/t3-fix-flaky-login".into());
    t.branch = Some("t3/fix-flaky-login".into());
    let project = t.project.clone();
    s.model.project_scripts = vec![(
        project,
        vec![ProjectScript {
            id: "test".into(),
            name: "Run tests".into(),
            icon: "test".into(),
        }],
    )];
    s.model.available_editors = vec!["zed".into(), "vscode".into()];
    s.model.git_status = Some(GitStatus {
        is_repo: true,
        provider_kind: Some("github".into()),
        has_primary_remote: true,
        ref_name: Some("t3/fix-flaky-login".into()),
        has_working_tree_changes: true,
        working_tree: LineTotals {
            insertions: 1234,
            deletions: 56,
        },
        has_upstream: true,
        ahead_count: 2,
        pr: Some(PrState::Open),
        ..GitStatus::default()
    });
}

/// A project folder that is not a git repository.
pub fn not_repo(s: &mut AppState) {
    s.model.git_status = Some(GitStatus::default());
    s.model.project_scripts = vec![(ProjectId("p-web".into()), Vec::new())];
}
