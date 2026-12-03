//! Which sidebar section each thread falls in, and their order. Ports upstream
//! `apps/web/src/components/Sidebar.logic.ts` (`resolveSidebarThreadSection`), `Sidebar.tsx`
//! (`partitionSidebarThreads`, `sidebarListItemsFresh`), and
//! `packages/client-runtime/src/state/threadInbox.ts` (`isThreadWorking`, the inbox and Working
//! sorts) and `threadSort.ts` (`sortSettledThreads`, `sortPinnedThreadsByOrderKey`). Tests from
//! `Sidebar.logic.test.ts` ("Working shelf", `sortInboxThreadsByReturn`).
//!
//! The Working shelf is upstream's default (`sidebarWorkingShelfEnabled` defaults to true).

use t3_kernel::{Thread, ThreadStatus};

use crate::status::effective_snoozed;

/// `SidebarSection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Pinned,
    Active,
    Working,
    Snoozed,
    Settled,
}

/// `resolveSidebarThreadSection`: snoozed beats settled beats pinned. Working is decided after,
/// among the threads this leaves active.
pub fn resolve_sidebar_thread_section(snoozed: bool, settled: bool, pinned: bool) -> Section {
    if snoozed {
        Section::Snoozed
    } else if settled {
        Section::Settled
    } else if pinned {
        Section::Pinned
    } else {
        Section::Active
    }
}

/// `isThreadWorking`: the runtime is active (or idle, holding background work) and nothing waits
/// on the user. Connection statuses only arise for an active runtime, so they count as working.
/// Upstream also keeps a settled plan turn with a proposed plan in the inbox; the model has no
/// plans yet.
pub fn is_thread_working(t: &Thread) -> bool {
    use ThreadStatus::*;
    matches!(
        t.status,
        Running | Preparing | Waiting | Connecting | Reconnecting | Offline
    )
}

/// Threads in each section, each in its upstream order.
#[derive(Debug, Default)]
pub struct Partition<'a> {
    pub pinned: Vec<&'a Thread>,
    pub active: Vec<&'a Thread>,
    pub working: Vec<&'a Thread>,
    pub snoozed: Vec<&'a Thread>,
    pub settled: Vec<&'a Thread>,
}

impl Partition<'_> {
    pub fn is_empty(&self) -> bool {
        self.pinned.is_empty()
            && self.active.is_empty()
            && self.working.is_empty()
            && self.snoozed.is_empty()
            && self.settled.is_empty()
    }
}

/// `sortInboxThreadsByReturn`'s timestamp: the latest of creation, unsettling, the run's request
/// and its end. The model's last activity stands in for the first three.
fn inbox_return_at(t: &Thread) -> i64 {
    t.updated_at_ms.max(t.completed_at_ms.unwrap_or(0))
}

/// `resolveSettledThreadTimestamp`: when it settled, else its last activity.
pub fn settled_at(t: &Thread) -> i64 {
    t.settled_at_ms.unwrap_or(t.updated_at_ms)
}

fn newest_first(threads: &mut [&Thread], at: impl Fn(&Thread) -> i64) {
    threads.sort_by(|a, b| at(b).cmp(&at(a)).then_with(|| a.id.0.cmp(&b.id.0)));
}

/// `partitionSidebarThreads` for the default sidebar (no project scope, no drag in flight).
pub fn partition(threads: &[Thread], now_ms: i64) -> Partition<'_> {
    let mut p = Partition::default();
    for t in threads {
        let section = resolve_sidebar_thread_section(
            effective_snoozed(t, now_ms),
            t.settled,
            t.pinned_at_ms.is_some(),
        );
        match section {
            Section::Snoozed => p.snoozed.push(t),
            Section::Settled => p.settled.push(t),
            Section::Pinned => p.pinned.push(t),
            _ if is_thread_working(t) => p.working.push(t),
            _ => p.active.push(t),
        }
    }
    // `sortPinnedThreadsByOrderKey`: a thread nobody arranged (no pin order key, which the model
    // lacks) sorts newest first by creation; last activity stands in for creation.
    newest_first(&mut p.pinned, |t| t.updated_at_ms);
    newest_first(&mut p.active, inbox_return_at);
    // `sortWorkingThreadsBySend`: by the user's latest message.
    newest_first(&mut p.working, |t| t.updated_at_ms);
    p.snoozed
        .sort_by_key(|t| (t.snoozed_until_ms.unwrap_or(0), t.id.0.clone()));
    newest_first(&mut p.settled, settled_at);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use ThreadStatus::*;
    use t3_kernel::ThreadId;

    fn thread(id: &str, status: ThreadStatus) -> Thread {
        Thread {
            id: ThreadId(id.into()),
            status,
            ..Thread::default()
        }
    }

    #[test]
    fn snoozed_beats_settled_beats_pinned() {
        assert_eq!(
            resolve_sidebar_thread_section(true, true, true),
            Section::Snoozed
        );
        assert_eq!(
            resolve_sidebar_thread_section(false, true, true),
            Section::Settled
        );
        assert_eq!(
            resolve_sidebar_thread_section(false, false, true),
            Section::Pinned
        );
        assert_eq!(
            resolve_sidebar_thread_section(false, false, false),
            Section::Active
        );
    }

    /// "folds away running threads and threads waiting on background work only".
    #[test]
    fn working_shelf_takes_running_and_waiting_threads_only() {
        assert!(is_thread_working(&thread("a", Running)));
        assert!(is_thread_working(&thread("a", Waiting)));
        assert!(!is_thread_working(&thread("a", Idle)));
        assert!(!is_thread_working(&thread("a", Approval)));
        assert!(!is_thread_working(&thread("a", NeedsInput)));
        assert!(!is_thread_working(&thread("a", Failed)));
    }

    #[test]
    fn partitions_into_sections() {
        let now = 1_000_000;
        let threads = vec![
            thread("working", Running),
            thread("active", Idle),
            Thread {
                pinned_at_ms: Some(1),
                ..thread("pinned-running", Running)
            },
            Thread {
                settled: true,
                ..thread("settled", Idle)
            },
            Thread {
                snoozed_until_ms: Some(now + 1),
                settled: true,
                ..thread("snoozed", Idle)
            },
            // A snooze that ended returns the thread to the inbox.
            Thread {
                snoozed_until_ms: Some(now - 1),
                ..thread("woke", Idle)
            },
            // A request ends a snooze early.
            Thread {
                snoozed_until_ms: Some(now + 1),
                ..thread("asks", Approval)
            },
        ];
        let p = partition(&threads, now);
        fn ids<'a>(v: &[&'a Thread]) -> Vec<&'a str> {
            v.iter().map(|t| t.id.0.as_str()).collect()
        }
        assert_eq!(ids(&p.pinned), ["pinned-running"]);
        assert_eq!(ids(&p.working), ["working"]);
        assert_eq!(ids(&p.snoozed), ["snoozed"]);
        assert_eq!(ids(&p.settled), ["settled"]);
        let mut active = ids(&p.active);
        active.sort();
        assert_eq!(active, ["active", "asks", "woke"]);
    }

    /// `sortInboxThreadsByReturn` "puts the thread that finished last on top, whatever its age".
    #[test]
    fn inbox_puts_the_thread_that_finished_last_on_top() {
        let threads = vec![
            Thread {
                updated_at_ms: 1100,
                ..thread("new", Idle)
            },
            Thread {
                updated_at_ms: 100,
                completed_at_ms: Some(1200),
                ..thread("old-finished-now", Idle)
            },
            Thread {
                updated_at_ms: 1130,
                ..thread("reopened", Idle)
            },
        ];
        let p = partition(&threads, 0);
        let ids: Vec<_> = p.active.iter().map(|t| t.id.0.as_str()).collect();
        assert_eq!(ids, ["old-finished-now", "reopened", "new"]);
    }

    #[test]
    fn settled_sorts_newest_settlement_first_then_by_id() {
        let settled = |id: &str, at: Option<i64>, updated: i64| Thread {
            settled: true,
            settled_at_ms: at,
            updated_at_ms: updated,
            ..thread(id, Idle)
        };
        let threads = vec![
            settled("b", Some(10), 0),
            settled("a", Some(10), 0),
            settled("c", None, 50),
            settled("d", Some(20), 99),
        ];
        let p = partition(&threads, 0);
        let ids: Vec<_> = p.settled.iter().map(|t| t.id.0.as_str()).collect();
        assert_eq!(ids, ["c", "d", "a", "b"]);
    }
}
