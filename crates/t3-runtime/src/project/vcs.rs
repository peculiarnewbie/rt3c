//! The selected thread's checkout status: which folder to watch, and `subscribeVcsStatus` events
//! folded into `t3_kernel::GitStatus`. Upstream at `UPSTREAM`: `packages/shared/src/git.ts`
//! (`applyGitStatusStreamEvent`, `mergeGitStatusParts`) and `ChatView.tsx`'s `gitCwd` (the
//! thread's worktree, else its project's folder).

use std::collections::HashMap;

use t3_kernel::{GitStatus, LineTotals, PrState};
use t3_wire::types::{
    OrchestrationV2ShellStreamItem, VcsStatusLocalResult, VcsStatusRemoteResult,
    VcsStatusRemoteResultPrState, VcsStatusStreamEvent,
};

/// Each project's folder and each thread's project and worktree, from the shell stream, so the
/// runtime loop knows which folder the selected thread's status comes from.
#[derive(Clone, Debug, Default)]
pub struct CwdIndex {
    project_roots: HashMap<String, String>,
    /// thread id -> (project id, worktree path)
    threads: HashMap<String, (String, Option<String>)>,
}

impl CwdIndex {
    pub fn apply(&mut self, item: &OrchestrationV2ShellStreamItem) {
        match item {
            OrchestrationV2ShellStreamItem::Snapshot(snap) => {
                // A snapshot without enrichment replaces everything; an enrichment one merges.
                if snap.resolved_repository_identity_roots.is_none() {
                    *self = Self::default();
                }
                for p in &snap.snapshot.projects {
                    self.project_roots
                        .insert(p.id.clone(), p.workspace_root.clone());
                }
                for t in &snap.snapshot.threads {
                    self.threads
                        .insert(t.id.clone(), (t.project_id.clone(), t.worktree_path.clone()));
                }
            }
            OrchestrationV2ShellStreamItem::ProjectUpdated(ev) => {
                self.project_roots
                    .insert(ev.project.id.clone(), ev.project.workspace_root.clone());
            }
            OrchestrationV2ShellStreamItem::ProjectRemoved(ev) => {
                self.project_roots.remove(&ev.project_id);
            }
            OrchestrationV2ShellStreamItem::ThreadUpdated(ev) => {
                let t = &ev.thread;
                self.threads
                    .insert(t.id.clone(), (t.project_id.clone(), t.worktree_path.clone()));
            }
            OrchestrationV2ShellStreamItem::ThreadRemoved(ev) => {
                self.threads.remove(&ev.thread_id);
            }
            OrchestrationV2ShellStreamItem::Synchronized
            | OrchestrationV2ShellStreamItem::SnapshotRequired
            | OrchestrationV2ShellStreamItem::Unknown(_) => {}
        }
    }

    /// `gitCwd`: the thread's worktree, else its project's folder.
    pub fn cwd_for(&self, thread_id: &str) -> Option<String> {
        let (project, worktree) = self.threads.get(thread_id)?;
        worktree
            .clone()
            .or_else(|| self.project_roots.get(project).cloned())
    }
}

fn count(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

fn apply_local(status: &mut GitStatus, local: &VcsStatusLocalResult) {
    status.is_repo = local.is_repo;
    status.provider_kind = local
        .source_control_provider
        .as_ref()
        .map(|p| p.kind.clone());
    status.has_primary_remote = local.has_primary_remote;
    status.is_default_ref = local.is_default_ref;
    status.ref_name = local.ref_name.clone();
    status.has_working_tree_changes = local.has_working_tree_changes;
    status.working_tree = LineTotals {
        insertions: count(local.working_tree.insertions),
        deletions: count(local.working_tree.deletions),
    };
    status.branch_changes = local.branch_changes.as_ref().map(|b| {
        (
            b.base_ref.clone(),
            LineTotals {
                insertions: count(b.insertions),
                deletions: count(b.deletions),
            },
        )
    });
}

/// The remote part; `None` is `EMPTY_GIT_STATUS_REMOTE` (no upstream, nothing ahead or behind).
fn apply_remote(status: &mut GitStatus, remote: Option<&VcsStatusRemoteResult>) {
    status.has_upstream = remote.is_some_and(|r| r.has_upstream);
    status.ahead_count = remote.map_or(0, |r| count(r.ahead_count));
    status.behind_count = remote.map_or(0, |r| count(r.behind_count));
    status.ahead_of_default_count = remote.and_then(|r| r.ahead_of_default_count).map(count);
    status.pr = remote.and_then(|r| r.pr.as_ref()).and_then(|pr| match pr.state {
        VcsStatusRemoteResultPrState::Open => Some(PrState::Open),
        VcsStatusRemoteResultPrState::Closed => Some(PrState::Closed),
        VcsStatusRemoteResultPrState::Merged => Some(PrState::Merged),
        VcsStatusRemoteResultPrState::Unknown => None,
    });
}

/// `applyGitStatusStreamEvent`: a snapshot replaces both parts; a local or remote update
/// replaces its part and keeps the other (a remote update before any status assumes a repo).
pub fn apply_vcs_event(current: Option<&GitStatus>, event: &VcsStatusStreamEvent) -> GitStatus {
    let mut next = current.cloned().unwrap_or_default();
    match event {
        VcsStatusStreamEvent::Snapshot(snap) => {
            apply_local(&mut next, &snap.local);
            apply_remote(&mut next, snap.remote.as_ref());
        }
        VcsStatusStreamEvent::LocalUpdated(ev) => {
            apply_local(&mut next, &ev.local);
            if current.is_none() {
                apply_remote(&mut next, None);
            }
        }
        VcsStatusStreamEvent::RemoteUpdated(ev) => {
            if current.is_none() {
                next = GitStatus {
                    is_repo: true,
                    ..GitStatus::default()
                };
            }
            apply_remote(&mut next, ev.remote.as_ref());
        }
        VcsStatusStreamEvent::Unknown(_) => {}
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(json: serde_json::Value) -> VcsStatusStreamEvent {
        serde_json::from_value(json).expect("event parses")
    }

    fn local(ref_name: &str, insertions: i64) -> serde_json::Value {
        serde_json::json!({
            "isRepo": true,
            "hasPrimaryRemote": false,
            "isDefaultRef": true,
            "refName": ref_name,
            "hasWorkingTreeChanges": insertions > 0,
            "workingTree": { "files": [], "insertions": insertions, "deletions": 0 },
        })
    }

    #[test]
    fn folds_snapshot_local_and_remote_updates() {
        let snap = event(serde_json::json!({
            "_tag": "snapshot",
            "local": local("main", 0),
            "remote": null,
        }));
        let status = apply_vcs_event(None, &snap);
        assert_eq!(status, t3_kernel::fixture::sample_git_status());

        let remote = event(serde_json::json!({
            "_tag": "remoteUpdated",
            "remote": { "hasUpstream": true, "aheadCount": 2, "behindCount": 0, "pr": {
                "number": 7, "title": "t", "url": "u", "baseRef": "main", "headRef": "f",
                "state": "open",
            } },
        }));
        let status = apply_vcs_event(Some(&status), &remote);
        assert_eq!((status.has_upstream, status.ahead_count), (true, 2));
        assert_eq!(status.pr, Some(PrState::Open));
        assert_eq!(status.ref_name.as_deref(), Some("main"));

        let local_update = event(serde_json::json!({
            "_tag": "localUpdated",
            "local": local("feature", 5),
        }));
        let status = apply_vcs_event(Some(&status), &local_update);
        assert_eq!(status.ref_name.as_deref(), Some("feature"));
        assert_eq!(status.working_tree.insertions, 5);
        // The remote part survives a local update.
        assert_eq!(status.ahead_count, 2);
    }

    #[test]
    fn a_remote_update_first_assumes_a_repository() {
        let remote = event(serde_json::json!({ "_tag": "remoteUpdated", "remote": null }));
        let status = apply_vcs_event(None, &remote);
        assert!(status.is_repo);
        assert_eq!(status.ref_name, None);
    }
}
