//! What a thread action does to the model before the server answers, and what goes to the
//! server. Upstream: the optimistic updates in
//! `packages/client-runtime/src/state/threadCommands.ts` (`applySettle`, `applySnooze` and the
//! `optimistic.wrap` callbacks for unsettle, unsnooze, pin, unpin and the reorders), the
//! guards in `apps/web/src/hooks/useThreadActions.ts`, and the copy items of the thread menu
//! (`Sidebar.tsx`).
//!
//! Rename, regenerate title, archive and delete change nothing until the server's shell update
//! (upstream shows none of them early either). Mark unread updates `last_visited_at_ms` as
//! upstream's local fallback does; the server's update agrees.

use super::{Model, Thread, ThreadId, ThreadStatus, can_snooze, top_of_pinned_run_order_key};
use crate::Intent;

/// What the shell does after [`apply_thread_action`].
#[derive(Clone, Debug, PartialEq)]
pub enum ThreadActionOutcome {
    /// Nothing to send (an unknown thread, or upstream refuses the action).
    Ignored,
    /// Send this intent to the server (fields resolved, such as a pin's order key).
    Send(Intent),
    /// Write this text to the clipboard.
    Copy(String),
}

/// `threadRuntimeCanArchive`: archive is refused while a run prepares, starts or runs.
pub fn can_archive_thread(thread: &Thread) -> bool {
    !matches!(thread.status, ThreadStatus::Running | ThreadStatus::Preparing)
}

/// `hasCompletedRun && !isRunning` in the thread menu: the latest run finished on its own
/// (`canMarkLatestRunUnread`) and nothing runs now.
pub fn can_mark_thread_unread(thread: &Thread) -> bool {
    thread.completed_at_ms.is_some() && !thread.latest_run_stopped && can_archive_thread(thread)
}

/// The settle guard in `applySettle`: a thread that runs or waits on the user isn't shown as
/// settled until the server accepts it.
fn settle_shows_at_once(thread: &Thread) -> bool {
    !matches!(
        thread.status,
        ThreadStatus::Running
            | ThreadStatus::Preparing
            | ThreadStatus::Waiting
            | ThreadStatus::NeedsInput
            | ThreadStatus::Approval
    )
}

/// `hostedSegment`: `encodeURIComponent`, then `. ! ~ * ' ( )` escaped too, so only ASCII
/// letters, digits, `-` and `_` stay as they are.
fn hosted_segment(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for byte in id.bytes() {
        if byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `DEFAULT_HOSTED_APP_URL`.
pub const HOSTED_APP_URL: &str = "https://app.t3.codes";

/// `hostedThreadLink`: the link Copy → Thread and the `thread.copyReference` key copy, which
/// opens the thread from anywhere. Upstream also puts a composer-chip fragment on the clipboard
/// beside it; rt3c copies the link only.
pub fn thread_reference_link(thread: &Thread) -> String {
    format!(
        "{HOSTED_APP_URL}/threads/{}/{}",
        hosted_segment(&thread.environment_id),
        hosted_segment(&thread.id.0)
    )
}

/// Copy → Path: the thread's worktree, else its project's folder.
pub fn thread_workspace_path(model: &Model, thread: &Thread) -> Option<String> {
    thread
        .worktree_path
        .clone()
        .or_else(|| model.project(&thread.project).map(|p| p.path.clone()))
}

fn thread_mut<'a>(model: &'a mut Model, id: &ThreadId) -> Option<&'a mut Thread> {
    model.threads.iter_mut().find(|t| &t.id == id)
}

/// Applies a thread action ([`Intent::thread_action_target`] is `Some`) to `model` as upstream
/// shows it before the server answers, and says what to send. Other intents are `Ignored`.
pub fn apply_thread_action(model: &mut Model, intent: Intent) -> ThreadActionOutcome {
    use ThreadActionOutcome::*;
    let now = model.now_ms;
    let Some(id) = intent.thread_action_target().cloned() else {
        return Ignored;
    };
    // Resolved before the thread is borrowed: it reads every pinned thread.
    let top_key = top_of_pinned_run_order_key(&model.threads);
    let project_path = model
        .thread(&id)
        .and_then(|t| thread_workspace_path(model, t));
    let Some(t) = thread_mut(model, &id) else {
        return Ignored;
    };
    match intent {
        Intent::PinThread { thread, order_key } => {
            let order_key = order_key.or(top_key);
            if t.pinned_at_ms.is_none() {
                t.pin_order_key = order_key.clone();
            }
            t.pinned_at_ms.get_or_insert(now);
            if t.settled {
                t.settled = false;
                t.settled_at_ms = None;
                t.unsettled_at_ms = Some(now);
            }
            t.snoozed_until_ms = None;
            t.snoozed_at_ms = None;
            Send(Intent::PinThread { thread, order_key })
        }
        Intent::UnpinThread(thread) => {
            t.pinned_at_ms = None;
            t.pin_order_key = None;
            Send(Intent::UnpinThread(thread))
        }
        Intent::SettleThread(thread) => {
            if settle_shows_at_once(t) {
                t.settled_at_ms = if t.settled {
                    t.settled_at_ms.or(Some(now))
                } else {
                    Some(now)
                };
                t.settled = true;
                t.unsettled_at_ms = None;
                t.active_order_key = None;
                t.pinned_at_ms = None;
                t.pin_order_key = None;
                t.snoozed_until_ms = None;
                t.snoozed_at_ms = None;
            }
            Send(Intent::SettleThread(thread))
        }
        Intent::UnsettleThread(thread) => {
            if t.settled {
                t.unsettled_at_ms = Some(now);
            }
            t.settled = false;
            t.settled_at_ms = None;
            Send(Intent::UnsettleThread(thread))
        }
        Intent::SnoozeThread { thread, until_ms } => {
            // `snoozeThread` refuses (ThreadSnoozeBlockedError) without sending.
            if !can_snooze(t) {
                return Ignored;
            }
            if until_ms > now {
                t.snoozed_until_ms = Some(until_ms);
                t.snoozed_at_ms = Some(now);
            }
            Send(Intent::SnoozeThread { thread, until_ms })
        }
        Intent::UnsnoozeThread(thread) => {
            t.snoozed_until_ms = None;
            t.snoozed_at_ms = None;
            Send(Intent::UnsnoozeThread(thread))
        }
        Intent::RenameThread { thread, title } => {
            let title = title.trim();
            if title.is_empty() || title == t.title {
                return Ignored;
            }
            Send(Intent::RenameThread {
                thread,
                title: title.to_owned(),
            })
        }
        Intent::MarkThreadUnread(thread) => {
            if !can_mark_thread_unread(t) {
                return Ignored;
            }
            // `markThreadUnread` in `uiStateStore.ts`: visited just before the run ended.
            t.last_visited_at_ms = t.completed_at_ms.map(|done| done - 1);
            Send(Intent::MarkThreadUnread(thread))
        }
        Intent::ArchiveThread(thread) => {
            if !can_archive_thread(t) {
                return Ignored;
            }
            Send(Intent::ArchiveThread(thread))
        }
        Intent::ReorderPinnedThread { thread, order_key } => {
            t.pin_order_key = Some(order_key.clone());
            Send(Intent::ReorderPinnedThread { thread, order_key })
        }
        Intent::ReorderActiveThread { thread, order_key } => {
            t.active_order_key = Some(order_key.clone());
            Send(Intent::ReorderActiveThread { thread, order_key })
        }
        intent @ (Intent::RegenerateThreadTitle(_) | Intent::DeleteThread(_)) => Send(intent),
        Intent::CopyThreadPath(_) => project_path.map_or(Ignored, Copy),
        Intent::CopyThreadBranch(_) => t.branch.clone().map_or(Ignored, Copy),
        Intent::CopyThreadReference(_) => Copy(thread_reference_link(t)),
        Intent::CopyThreadId(_) => Copy(t.id.0.clone()),
        _ => Ignored,
    }
}

#[cfg(test)]
#[path = "thread_actions_tests.rs"]
mod tests;
