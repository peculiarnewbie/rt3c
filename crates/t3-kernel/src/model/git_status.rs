//! The selected thread's checkout as the thread details card shows it: the server's
//! `subscribeVcsStatus` stream folded into one status (upstream `VcsStatusResult`), and the pure
//! logic upstream derives the card's rows from. Upstream at `UPSTREAM`:
//! `packages/client-runtime/src/state/gitActions.ts` / `apps/web/src/components/GitActionsControl.logic.ts`
//! (`resolveQuickAction`, `resolveChangesTotals`) and `BranchToolbar.logic.ts`
//! (`resolveBranchToolbarValue`), with their test cases below.

/// A pull request's state (`VcsStatusRemoteResult.pr.state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrState {
    Open,
    Closed,
    Merged,
}

/// Line totals of a set of changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineTotals {
    pub insertions: u64,
    pub deletions: u64,
}

/// The checkout's status (`VcsStatusResult`: the local part merged with the remote part, which
/// is absent until the server has checked the remote).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GitStatus {
    pub is_repo: bool,
    /// `sourceControlProvider.kind`, such as `github` or `gitlab`; `None` when unknown.
    pub provider_kind: Option<String>,
    pub has_primary_remote: bool,
    pub is_default_ref: bool,
    /// The checked-out branch; `None` on a detached HEAD.
    pub ref_name: Option<String>,
    pub has_working_tree_changes: bool,
    /// Uncommitted changes.
    pub working_tree: LineTotals,
    /// Changes on the branch against its base ref (`branchChanges`), when the server worked
    /// them out: `(baseRef, totals)`.
    pub branch_changes: Option<(Option<String>, LineTotals)>,
    pub has_upstream: bool,
    pub ahead_count: u64,
    pub behind_count: u64,
    pub ahead_of_default_count: Option<u64>,
    /// The branch's pull request, if any.
    pub pr: Option<PrState>,
}

/// What the git quick action does (`GitQuickAction.kind` and, for `run_action`, its action).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitQuickActionKind {
    /// `show_hint`: disabled; the hint explains why.
    ShowHint,
    OpenPublish,
    RunPull,
    Commit,
    CommitPush,
    CommitPushPr,
    Push,
    CreatePr,
}

/// The card's git quick action: label, kind, and whether it can run now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitQuickAction {
    pub label: String,
    pub kind: GitQuickActionKind,
    pub disabled: bool,
    /// Why a `ShowHint` action is disabled.
    pub hint: Option<String>,
}

/// How the provider names a change request (`changeRequestTermKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Term {
    Pr,
    Mr,
    Cr,
}

/// `changeRequestTerminologyFor`: GitLab says merge request; the other known providers (and an
/// unknown status) pull request; an unrecognised provider change request.
fn term(status: &GitStatus) -> Term {
    match status.provider_kind.as_deref() {
        None => Term::Pr,
        Some("gitlab") => Term::Mr,
        Some(
            "github" | "bitbucket" | "azure-devops" | "forgejo" | "cursor-origin"
            | "tanstack-source" | "gitcafe",
        ) => Term::Pr,
        Some(_) => Term::Cr,
    }
}

fn hint(label: &str, hint: impl Into<String>) -> GitQuickAction {
    GitQuickAction {
        label: label.into(),
        kind: GitQuickActionKind::ShowHint,
        disabled: true,
        hint: Some(hint.into()),
    }
}

fn run(label: impl Into<String>, kind: GitQuickActionKind) -> GitQuickAction {
    GitQuickAction {
        label: label.into(),
        kind,
        disabled: false,
        hint: None,
    }
}

/// `resolveQuickAction`: the one git action the card offers for `status`.
pub fn resolve_quick_action(
    status: Option<&GitStatus>,
    is_busy: bool,
    is_default_ref: bool,
    has_primary_remote: bool,
) -> GitQuickAction {
    use GitQuickActionKind::*;
    if is_busy {
        return hint("Commit", "Git action in progress.");
    }
    let Some(status) = status else {
        return hint("Commit", "Git status is unavailable.");
    };
    let term = term(status);
    let (pr_short, pr_long) = match term {
        Term::Pr => ("PR", "pull request"),
        Term::Mr => ("MR", "merge request"),
        Term::Cr => ("change request", "change request"),
    };
    let has_changes = status.has_working_tree_changes;
    let has_open_pr = status.pr == Some(PrState::Open);
    let is_ahead = status.ahead_count > 0;
    let has_default_branch_delta = status.ahead_of_default_count.unwrap_or(status.ahead_count) > 0;
    let is_behind = status.behind_count > 0;
    let up_to_date = "Branch is up to date. No action needed.";

    if status.ref_name.is_none() {
        return hint(
            "Commit",
            format!("Create and checkout a ref before pushing or opening a {pr_long}."),
        );
    }
    if has_changes {
        if is_behind || (!status.has_upstream && !has_primary_remote) {
            return run("Commit", Commit);
        }
        if has_open_pr || is_default_ref {
            return run("Commit & push", CommitPush);
        }
        return run(format!("Commit, push & {pr_short}"), CommitPushPr);
    }
    if !status.has_upstream {
        if !has_primary_remote {
            return run("Publish repository", OpenPublish);
        }
        if !is_ahead {
            if has_open_pr {
                return hint("Commit", up_to_date);
            }
            return hint("Push", "No local commits to push.");
        }
        if has_open_pr || is_default_ref {
            return run("Push", Push);
        }
        return run(format!("Push & create {pr_short}"), CreatePr);
    }
    if is_ahead && is_behind {
        return hint(
            "Sync ref",
            "Branch has diverged from upstream. Rebase/merge first.",
        );
    }
    if is_behind {
        return run("Pull", RunPull);
    }
    if is_ahead {
        if has_open_pr || is_default_ref {
            return run("Push", Push);
        }
        return run(format!("Push & create {pr_short}"), CreatePr);
    }
    if has_open_pr && status.has_upstream {
        return hint("Commit", up_to_date);
    }
    if has_default_branch_delta && !is_default_ref {
        return run(format!("Create {pr_short}"), CreatePr);
    }
    hint("Commit", up_to_date)
}

/// `resolveChangesTotals` from the status alone (rt3c doesn't ask for the branch-range diff
/// preview): the branch's changes when it has any, else the uncommitted ones when there are
/// any, else the branch's (zero) changes if known, else the (zero) uncommitted ones.
/// `base_ref: None` reads "Uncommitted"; `Some(ref)` reads "vs ref".
pub fn resolve_changes_totals(status: Option<&GitStatus>) -> Option<(Option<String>, LineTotals)> {
    let status = status?;
    let any = |t: &LineTotals| t.insertions > 0 || t.deletions > 0;
    let tree = (None, status.working_tree);
    Some(match &status.branch_changes {
        Some(branch) if any(&branch.1) => branch.clone(),
        _ if any(&tree.1) => tree,
        Some(branch) => branch.clone(),
        None => tree,
    })
}

/// `formatDiffCount`: `Intl.NumberFormat` in English, so thousands get commas.
pub fn format_diff_count(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// The thread's workspace mode (`EnvMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvMode {
    Local,
    Worktree,
}

/// `resolveBranchToolbarValue`: the branch the card's branch row names. `current_git_branch` is
/// `None` until the status is known and `Some(None)` on a detached HEAD.
pub fn resolve_branch_toolbar_value(
    env_mode: EnvMode,
    active_worktree_path: Option<&str>,
    active_thread_branch: Option<&str>,
    current_git_branch: Option<Option<&str>>,
) -> Option<String> {
    if env_mode == EnvMode::Worktree && active_worktree_path.is_none() {
        return active_thread_branch
            .or(current_git_branch.flatten())
            .map(str::to_owned);
    }
    match current_git_branch {
        None => active_thread_branch.map(str::to_owned),
        Some(branch) => branch.map(str::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use super::GitQuickActionKind::*;
    use super::*;

    /// The test file's `status()`: a clean feature branch, synced with its upstream.
    fn status() -> GitStatus {
        GitStatus {
            is_repo: true,
            has_primary_remote: true,
            ref_name: Some("feature/test".into()),
            has_upstream: true,
            ..GitStatus::default()
        }
    }

    fn quick(status: &GitStatus, is_default_ref: bool) -> GitQuickAction {
        resolve_quick_action(Some(status), false, is_default_ref, true)
    }

    #[test]
    fn clean_ahead_with_an_open_pr_prefers_push() {
        let s = GitStatus {
            ahead_count: 3,
            pr: Some(PrState::Open),
            ..status()
        };
        let q = quick(&s, false);
        assert_eq!((q.kind, q.label.as_str()), (Push, "Push"));
    }

    #[test]
    fn synced_but_ahead_of_default_enables_create_pr() {
        let s = GitStatus {
            ahead_of_default_count: Some(2),
            ..status()
        };
        let q = quick(&s, false);
        assert_eq!((q.kind, q.label.as_str(), q.disabled), (CreatePr, "Create PR", false));
    }

    #[test]
    fn default_ref_with_changes_commits_and_pushes() {
        let s = GitStatus {
            ref_name: Some("main".into()),
            has_working_tree_changes: true,
            ..status()
        };
        let q = quick(&s, true);
        assert_eq!(
            (q.kind, q.label.as_str(), q.disabled),
            (CommitPush, "Commit & push", false)
        );
    }

    #[test]
    fn default_ref_clean_and_ahead_pushes_with_or_without_upstream() {
        let with = GitStatus {
            ref_name: Some("main".into()),
            ahead_count: 1,
            ..status()
        };
        assert_eq!(quick(&with, true).kind, Push);
        let without = GitStatus {
            has_upstream: false,
            ..with
        };
        let q = quick(&without, true);
        assert_eq!((q.kind, q.label.as_str()), (Push, "Push"));
    }

    #[test]
    fn local_changes_behind_upstream_commit_without_pushing() {
        let behind = GitStatus {
            has_working_tree_changes: true,
            behind_count: 2,
            ..status()
        };
        let commit = run("Commit", Commit);
        assert_eq!(quick(&behind, false), commit);
        let with_pr = GitStatus {
            pr: Some(PrState::Open),
            ..behind
        };
        assert_eq!(quick(&with_pr, false), commit);
    }

    #[test]
    fn a_repository_without_a_remote_offers_publish() {
        // The parity capture's `git init` repository: `main`, no remote, nothing changed.
        let s = GitStatus {
            ref_name: Some("main".into()),
            is_default_ref: true,
            has_primary_remote: false,
            has_upstream: false,
            ..status()
        };
        let q = resolve_quick_action(Some(&s), false, true, false);
        assert_eq!((q.kind, q.label.as_str(), q.disabled), (OpenPublish, "Publish repository", false));
    }

    #[test]
    fn busy_unknown_and_detached_are_hints() {
        assert_eq!(resolve_quick_action(None, false, false, true).kind, ShowHint);
        assert_eq!(
            resolve_quick_action(Some(&status()), true, false, true).hint.as_deref(),
            Some("Git action in progress.")
        );
        let detached = GitStatus {
            ref_name: None,
            ..status()
        };
        assert_eq!(
            quick(&detached, false).hint.as_deref(),
            Some("Create and checkout a ref before pushing or opening a pull request.")
        );
        let gitlab = GitStatus {
            provider_kind: Some("gitlab".into()),
            ahead_of_default_count: Some(1),
            ..status()
        };
        assert_eq!(quick(&gitlab, false).label, "Create MR");
    }

    /// `BranchToolbar.logic.test.ts`'s `resolveBranchToolbarValue` table, with the thread's
    /// branch `main`.
    #[test]
    fn branch_toolbar_value() {
        let cases: [(EnvMode, Option<&str>, Option<Option<&str>>, Option<&str>); 5] = [
            // the checkout's branch
            (EnvMode::Local, None, Some(Some("feature")), Some("feature")),
            // no branch on a detached HEAD
            (EnvMode::Local, None, Some(None), None),
            // the thread's branch until status loads
            (EnvMode::Local, None, None, Some("main")),
            // no branch on a detached worktree
            (EnvMode::Worktree, Some("/repo-wt"), Some(None), None),
            // the new worktree's base, not the checkout's
            (EnvMode::Worktree, None, Some(None), Some("main")),
        ];
        for (mode, worktree, current, expected) in cases {
            assert_eq!(
                resolve_branch_toolbar_value(mode, worktree, Some("main"), current).as_deref(),
                expected,
                "{mode:?} {worktree:?} {current:?}"
            );
        }
    }

    #[test]
    fn changes_totals_prefer_the_side_with_changes() {
        let tree = LineTotals {
            insertions: 3,
            deletions: 1,
        };
        let s = GitStatus {
            working_tree: tree,
            branch_changes: Some((Some("main".into()), LineTotals::default())),
            ..status()
        };
        assert_eq!(resolve_changes_totals(Some(&s)), Some((None, tree)));
        let clean = GitStatus {
            working_tree: LineTotals::default(),
            ..s.clone()
        };
        assert_eq!(
            resolve_changes_totals(Some(&clean)),
            Some((Some("main".into()), LineTotals::default()))
        );
        assert_eq!(resolve_changes_totals(Some(&status())), Some((None, LineTotals::default())));
        assert_eq!(resolve_changes_totals(None), None);
        assert_eq!(format_diff_count(0), "0");
        assert_eq!(format_diff_count(1234567), "1,234,567");
    }
}
