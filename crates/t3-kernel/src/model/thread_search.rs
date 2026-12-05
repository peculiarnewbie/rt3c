//! The sidebar's thread search. Upstream: `searchSidebarThreads` in
//! `apps/web/src/components/Sidebar.logic.ts`, ranking with `rankSearchItems` and
//! `scoreThreadSearch` from `packages/shared/src/paletteSearch.ts` ([`super::palette_search`])
//! over `threadSearchSubject(thread, null)`.
//!
//! The query is [`crate::AppState::sidebar_search`]; the server's message matches for it are
//! [`super::Model::thread_search`].

use super::palette_search::{Rank, ThreadSubject, fold_search_query, match_class, score_thread_search};
use super::{Thread, ThreadId};

/// What `searchSidebarThreads` returns: title (and branch) matches, best first, then threads
/// listed only because their messages match, in the server's order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SidebarSearchResults<'a> {
    pub title_matches: Vec<&'a Thread>,
    pub content_matches: Vec<&'a Thread>,
}

impl SidebarSearchResults<'_> {
    /// Every result in the order the list shows them.
    pub fn all(&self) -> impl Iterator<Item = &Thread> {
        self.title_matches
            .iter()
            .chain(&self.content_matches)
            .copied()
    }

    pub fn is_empty(&self) -> bool {
        self.title_matches.is_empty() && self.content_matches.is_empty()
    }
}

/// `threadSearchSubject(thread, null)`: no project or environment label (the sidebar shows
/// them), and the last activity standing in for the user's latest message.
pub fn thread_search_subject(thread: &Thread) -> ThreadSubject {
    ThreadSubject {
        id: thread.id.0.clone(),
        title: thread.title.clone(),
        branch: thread.branch.clone(),
        project_title: None,
        environment_label: None,
        activity_at: Some(thread.updated_at_ms),
        opens: None,
    }
}

/// `rankSearchItems`: scored items best first; typos are tried only when nothing matched at a
/// word start.
pub fn rank_search_items<T>(items: &[T], score: impl Fn(&T, bool) -> Option<Rank>) -> Vec<(&T, Rank)> {
    let rank = |typos: bool| -> Vec<(&T, Rank)> {
        items
            .iter()
            .filter_map(|item| score(item, typos).map(|rank| (item, rank)))
            .collect()
    };
    let mut ranked = rank(false);
    if !ranked.iter().any(|(_, r)| r.strong) {
        ranked = rank(true);
    }
    // Use reorders whole words or prefixes among themselves, never a prefix above a whole word.
    ranked.sort_by(|(_, a), (_, b)| {
        b.word_match()
            .cmp(&a.word_match())
            .then(match_class(b.quality).cmp(&match_class(a.quality)))
            .then(b.whole_word().cmp(&a.whole_word()))
            .then(b.score.total_cmp(&a.score))
    });
    ranked
}

/// Whether the sidebar is searching: the query has something besides spaces.
pub fn is_searching(query: &str) -> bool {
    !query.trim().is_empty()
}

/// `searchSidebarThreads`: `threads` matching `query` by title or branch, ranked as the command
/// palette ranks them (palette picks off), then the threads in `content_matches` (the server's
/// message matches, [`super::Model::thread_search`]) not already listed. Empty for a blank query.
pub fn search_sidebar_threads<'a>(
    threads: &'a [Thread],
    query: &str,
    content_matches: &[ThreadId],
    now_ms: i64,
) -> SidebarSearchResults<'a> {
    let normalized = fold_search_query(query);
    if normalized.is_empty() {
        return SidebarSearchResults::default();
    }
    let title_matches: Vec<&Thread> = rank_search_items(threads, |thread, typos| {
        score_thread_search(&normalized, &thread_search_subject(thread), now_ms, typos)
    })
    .into_iter()
    .map(|(thread, _)| thread)
    .collect();
    let content_matches = content_matches
        .iter()
        .filter_map(|id| threads.iter().find(|t| &t.id == id))
        .filter(|t| !title_matches.iter().any(|listed| listed.id == t.id))
        .collect();
    SidebarSearchResults {
        title_matches,
        content_matches,
    }
}

/// `messageSearchTokens(query).long.length > 0`: the server searches messages only for a word
/// of three or more characters (two for Chinese, Japanese or Korean).
pub fn searches_messages(query: &str) -> bool {
    query.split_whitespace().any(|token| {
        let len = token.chars().count();
        len >= 3
            || (len == 2
                && token.chars().any(|c| {
                    matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0xac00..=0xd7af)
                }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "ranks word matches by recent use, then lists message matches once".
    #[test]
    fn ranks_word_matches_by_recent_use_then_lists_message_matches_once() {
        let day = |d: i64| 1_792_454_400_000 + (d - 20) * 86_400_000; // 2026-10-<d>
        let thread = |id: &str, title: &str, at: i64| Thread {
            id: ThreadId(id.into()),
            title: title.into(),
            updated_at_ms: at,
            ..Thread::default()
        };
        let threads = vec![
            thread("thread-1", "Fix workspace search", day(20)),
            thread("thread-2", "Review providers", day(22)),
            thread("thread-3", "WORKTREE cleanup", 1_788_220_800_000), // 2026-09-01
            thread("thread-4", "Homework notes", day(22)),
        ];
        let now = day(23);
        let content = [ThreadId("thread-1".into()), ThreadId("thread-2".into())];
        let results = search_sidebar_threads(&threads, "work", &content, now);
        let ids = |v: &[&Thread]| v.iter().map(|t| t.id.0.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&results.title_matches), ["thread-1", "thread-3", "thread-4"]);
        assert_eq!(ids(&results.content_matches), ["thread-2"]);
        assert!(search_sidebar_threads(&threads, "   ", &content, now).is_empty());
    }

    #[test]
    fn searches_messages_from_three_letters() {
        assert!(!searches_messages("ab cd"));
        assert!(searches_messages("ab cde"));
        assert!(searches_messages("日本"));
    }
}
