//! Extra threads for the sidebar's action scenes (reorder, search). Push them onto
//! [`super::sample_model`]'s threads; the sample rows stay where they are.

use super::{MIN, NOW_MS, thread};
use crate::model::*;

/// Pinned threads for the reorder scenes: three placed by hand (order keys `a0` < `a1` < `a2`,
/// so they show in that order whatever their age) and one pinned before order keys existed,
/// which sorts after them by pin time. Plus two Active threads with hand-placed keys.
pub fn pinned_showcase() -> Vec<Thread> {
    let pinned = |n: usize, title: &str, mins_ago: i64, key: Option<&str>| {
        let mut t = thread(&format!("t-p{n}"), "p-web", title, ThreadStatus::Idle, mins_ago);
        t.pinned_at_ms = Some(NOW_MS - (mins_ago + 30) * MIN);
        t.pin_order_key = key.map(str::to_owned);
        t
    };
    let active = |n: usize, title: &str, mins_ago: i64, key: &str| {
        let mut t = thread(&format!("t-a{n}"), "p-api", title, ThreadStatus::Idle, mins_ago);
        t.active_order_key = Some(key.to_owned());
        t
    };
    vec![
        pinned(1, "Release checklist", 400, Some("a0")),
        pinned(2, "Design review notes", 15, Some("a1")),
        pinned(3, "Weekly metrics digest", 90, Some("a2")),
        pinned(4, "Old pinned scratchpad", 60 * 30, None),
        active(1, "Draft the API changelog", 45, "a0"),
        active(2, "Trim the CI matrix", 5, "a1"),
    ]
}

/// Threads whose titles exercise the sidebar search: whole words, prefixes, a word split by
/// punctuation, a near miss for the typo fallback, and non-Latin text.
pub fn search_showcase() -> Vec<Thread> {
    let t = |n: usize, project: &str, title: &str, mins_ago: i64| {
        thread(&format!("t-q{n}"), project, title, ThreadStatus::Idle, mins_ago)
    };
    let mut settled = t(6, "p-api", "Search index rebuild", 60 * 30);
    settled.settled = true;
    settled.settled_at_ms = Some(NOW_MS - 60 * 24 * MIN);
    vec![
        t(1, "p-web", "Sidebar search ranking", 8),
        t(2, "p-web", "Fix sidebar-search focus ring", 25),
        t(3, "p-api", "Researching the query planner", 70),
        t(4, "p-api", "Serach typo in the docs", 140),
        t(5, "p-web", "検索バーの修正", 300),
        settled,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn showcase_ids_are_unique_and_new() {
        let mut ids: Vec<String> = super::super::sample_model()
            .threads
            .into_iter()
            .chain(super::super::extra_threads())
            .chain(super::super::status_showcase())
            .chain(pinned_showcase())
            .chain(search_showcase())
            .map(|t| t.id.0)
            .collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }

    #[test]
    fn pinned_keys_order_the_pinned_rows() {
        let threads = pinned_showcase();
        let pinned: Vec<&Thread> = threads.iter().filter(|t| t.pinned_at_ms.is_some()).collect();
        let order: Vec<&str> = sort_pinned_threads_by_order_key(&pinned)
            .iter()
            .map(|t| t.id.0.as_str())
            .collect();
        assert_eq!(order, ["t-p1", "t-p2", "t-p3", "t-p4"]);
    }
}
