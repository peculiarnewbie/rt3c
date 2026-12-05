//! Which sidebar section each thread falls in, and their order. Ports upstream
//! `apps/web/src/components/Sidebar.logic.ts` (`resolveSidebarThreadSection`), `Sidebar.tsx`
//! (`partitionSidebarThreads`, `sidebarListItemsFresh`), and
//! `packages/client-runtime/src/state/threadInbox.ts` (`isThreadWorking`, the inbox and Working
//! sorts) and `threadSort.ts` (`sortSettledThreads`, `sortPinnedThreadsByOrderKey`). Tests from
//! `Sidebar.logic.test.ts` ("Working shelf", `sortInboxThreadsByReturn`).
//!
//! The Working shelf is upstream's default (`sidebarWorkingShelfEnabled` defaults to true).
//!
//! Pinned and Active read the order keys a drop writes (`sort_pinned_threads_by_order_key` and
//! `sort_active_threads_by_order_key`, in `t3_kernel`); the card's drag-to-reorder depends on
//! it. Upstream with the Working shelf on shows Active in inbox-return order
//! (`sortInboxThreadsByReturn`); the fixture keeps every thread's creation equal to its last
//! activity, so unarranged rows keep the same order here.

use t3_kernel::{
    SidebarListItem, SidebarListMarker, SidebarSection, Thread, ThreadStatus,
    sort_active_threads_by_order_key, sort_pinned_threads_by_order_key,
};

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

/// The threads in each section, each in its upstream order.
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
    // `sortPinnedThreadsByOrderKey`: keyed threads by key, then keyless ones newest first by
    // creation. A drop writes these keys.
    p.pinned = sort_pinned_threads_by_order_key(&p.pinned);
    // `sortActiveThreadsByOrderKey`: a thread's stored key, or for one nobody arranged an
    // implied key from its anchor, newest first.
    p.active = sort_active_threads_by_order_key(&p.active);
    // `sortWorkingThreadsBySend`: by the user's latest message.
    newest_first(&mut p.working, |t| t.updated_at_ms);
    p.snoozed
        .sort_by_key(|t| (t.snoozed_until_ms.unwrap_or(0), t.id.0.clone()));
    newest_first(&mut p.settled, settled_at);
    p
}

/// `sidebarListItemsFresh` in `Sidebar.tsx`: the flat list the drop target is resolved against,
/// markers and rows in drawing order. The Working, Snoozed and Settled rows past the sidebar's
/// visible page are included too; a row without a mounted element is simply never the row under
/// the pointer, and the Pinned and Active orders a drop writes do not depend on them.
pub fn list_items(s: &t3_kernel::AppState) -> Vec<SidebarListItem> {
    let part = partition(&s.model.threads, s.model.now_ms);
    let thread = |t: &Thread| SidebarListItem::Thread {
        thread: t.id.clone(),
        section: sidebar_section(t, s.model.now_ms),
    };
    let mut items = vec![SidebarListItem::Marker(SidebarListMarker::PinnedHeader)];
    items.extend(part.pinned.iter().map(|t| thread(t)));
    items.push(SidebarListItem::Marker(SidebarListMarker::PinnedDivider));
    items.push(SidebarListItem::Marker(
        SidebarListMarker::ActivePlaceholder,
    ));
    items.extend(part.active.iter().map(|t| thread(t)));
    if !part.working.is_empty() {
        items.push(SidebarListItem::Marker(SidebarListMarker::WorkingHeader));
        items.extend(part.working.iter().map(|t| thread(t)));
    }
    if !part.snoozed.is_empty() {
        items.push(SidebarListItem::Marker(SidebarListMarker::SnoozedHeader));
        items.extend(part.snoozed.iter().map(|t| thread(t)));
    }
    items.push(SidebarListItem::Marker(SidebarListMarker::SettledHeader));
    items.push(SidebarListItem::Marker(
        SidebarListMarker::SettledPlaceholder,
    ));
    items.extend(part.settled.iter().map(|t| thread(t)));
    items
}

/// The section a thread is drawn in (Working threads are Active for a drop: dropping one does
/// nothing, and a drop into Active never moves a Working row there).
fn sidebar_section(t: &Thread, now_ms: i64) -> SidebarSection {
    match resolve_sidebar_thread_section(
        effective_snoozed(t, now_ms),
        t.settled,
        t.pinned_at_ms.is_some(),
    ) {
        Section::Snoozed => SidebarSection::Snoozed,
        Section::Settled => SidebarSection::Settled,
        Section::Pinned => SidebarSection::Pinned,
        Section::Active if is_thread_working(t) => SidebarSection::Working,
        Section::Active => SidebarSection::Active,
        Section::Working => SidebarSection::Working,
    }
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

    /// `sortInboxThreadsByReturn` "puts the thread that finished last on top, whatever its age"
    /// is upstream's default Active order (the Working shelf is on). rt3c reads the Active order
    /// keys a drop writes instead; for unarranged rows those keys come from creation, which the
    /// fixture keeps equal to the last activity, so the sample and scenes keep upstream's order.
    #[test]
    fn active_reads_the_order_keys_a_drop_writes() {
        let threads = vec![
            Thread {
                active_order_key: Some("a1".into()),
                created_at_ms: 100,
                ..thread("keyed-new", Idle)
            },
            Thread {
                active_order_key: Some("a0".into()),
                created_at_ms: 10,
                ..thread("keyed-old", Idle)
            },
            // Unarranged rows take an implied key from creation, newest first.
            Thread {
                created_at_ms: 120,
                ..thread("unarranged-new", Idle)
            },
        ];
        let p = partition(&threads, 0);
        let ids: Vec<_> = p.active.iter().map(|t| t.id.0.as_str()).collect();
        // An unarranged Active row's implied key sits in a tier ahead of every arranged key.
        assert_eq!(ids, ["unarranged-new", "keyed-old", "keyed-new"]);
    }

    /// `sortPinnedThreadsByOrderKey`: keyed rows by key, then keyless rows newest first.
    #[test]
    fn pinned_reads_the_pin_order_keys_a_drop_writes() {
        let threads = vec![
            Thread {
                pinned_at_ms: Some(1),
                pin_order_key: Some("a2".into()),
                created_at_ms: 50,
                ..thread("third", Idle)
            },
            Thread {
                pinned_at_ms: Some(1),
                pin_order_key: Some("a0".into()),
                created_at_ms: 10,
                ..thread("first", Idle)
            },
            Thread {
                pinned_at_ms: Some(1),
                created_at_ms: 90,
                ..thread("keyless", Idle)
            },
        ];
        let p = partition(&threads, 0);
        let ids: Vec<_> = p.pinned.iter().map(|t| t.id.0.as_str()).collect();
        assert_eq!(ids, ["first", "third", "keyless"]);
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
