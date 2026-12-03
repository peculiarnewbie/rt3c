//! What a thread row says about its thread: status (Working, Done, Woke…), whether it recedes,
//! its times. Ports from upstream `apps/web/src/components/Sidebar.logic.ts`
//! (`resolveSidebarRowStatus`, `hasUnseenCompletion`, `shouldRecedeSidebarThread`,
//! `resolveSidebarRowAccessibility`), `packages/client-runtime/src/state/threadSettled.ts`
//! (`effectiveSnoozed`, `threadWokeAt`, `hasUnseenRunFailure`, `snoozeWakeLabel`),
//! `apps/web/src/components/sidebar/SidebarThreadRow.tsx` (`runStatus` / `topStatus`) and
//! `packages/shared/src/projectMonogram.ts`. Tests from `Sidebar.logic.test.ts` and
//! `threadSnoozed.test.ts`.

use t3_kernel::{Thread, ThreadStatus};

const MIN: i64 = 60_000;
/// Upstream `INDEFINITE_SNOOZE_UNTIL` (9999-12-31T23:59:59Z).
pub const INDEFINITE_SNOOZE_MS: i64 = 253_402_300_799_000;

/// `hasUnseenRunFailure`: the latest run failed after the user last saw the thread.
pub fn has_unseen_run_failure(t: &Thread) -> bool {
    match (t.completed_at_ms, t.last_visited_at_ms) {
        (_, None) | (None, _) => true,
        (Some(failed), Some(visited)) => failed > visited,
    }
}

/// `resolveSidebarRowStatus`: a failure the user has already opened settles to ready.
pub fn row_status(t: &Thread) -> ThreadStatus {
    // A runtime failure without a failed run has nothing to date it, so it stays.
    if t.status != ThreadStatus::Failed || t.completed_at_ms.is_none() || has_unseen_run_failure(t)
    {
        return t.status;
    }
    ThreadStatus::Idle
}

/// `hasUnseenCompletion`: the latest run ended after the user's last visit. Without a visit
/// marker nothing is manufactured.
pub fn has_unseen_completion(t: &Thread) -> bool {
    match (t.completed_at_ms, t.last_visited_at_ms) {
        (Some(done), Some(visited)) => done > visited,
        _ => false,
    }
}

/// `threadRaisedHandWhileSnoozed`, from what the model has: a request for the user or a
/// failure ends a snooze early. Upstream also checks the request is newer than the snooze.
fn raised_hand(t: &Thread) -> bool {
    matches!(
        t.status,
        ThreadStatus::Approval
            | ThreadStatus::NeedsInput
            | ThreadStatus::Request
            | ThreadStatus::Failed
            | ThreadStatus::Limited
    )
}

/// `effectiveSnoozed`.
pub fn effective_snoozed(t: &Thread, now_ms: i64) -> bool {
    t.snoozed_until_ms
        .is_some_and(|until| until > now_ms && !raised_hand(t))
}

/// `threadWokeAt`: when a snoozed thread woke, by its timer or by raising its hand (dated by its
/// last activity here; upstream dates it by the request or failure).
pub fn woke_at(t: &Thread, now_ms: i64) -> Option<i64> {
    let until = t.snoozed_until_ms?;
    if raised_hand(t) {
        return Some(t.updated_at_ms);
    }
    (until <= now_ms).then_some(until)
}

/// `isWoke` in `SidebarThreadRow`: woke after the user last looked, and not settled since.
pub fn is_woke(t: &Thread, now_ms: i64) -> bool {
    woke_at(t, now_ms).is_some_and(|w| t.last_visited_at_ms.is_none_or(|v| v < w)) && !t.settled
}

/// `shouldRecedeSidebarThread`: rows with nothing new for the user step back.
pub fn should_recede(
    status: ThreadStatus,
    is_unread: bool,
    is_woke: bool,
    is_active: bool,
    is_selected: bool,
) -> bool {
    use ThreadStatus::*;
    if is_active || is_selected || matches!(status, NeedsInput | Request) {
        return false;
    }
    match status {
        Preparing | Running | Waiting => true,
        Idle | Approval => !is_unread && !is_woke,
        _ => false,
    }
}

/// Which `--*-foreground` a status speaks in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// `text-info-foreground`
    Info,
    /// `text-muted-foreground`
    Muted,
    /// `text-warning-foreground`
    Warning,
    /// `text-indigo-600 dark:text-indigo-300`
    Indigo,
    /// `text-guest-foreground`
    Guest,
    /// `text-error-foreground`
    Error,
    /// `text-success-foreground`
    Success,
}

/// `TOP_STATUS_ICONS` keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusIcon {
    Connection,
    Working,
    Waiting,
    Input,
    Request,
    Approval,
    Failed,
    Done,
    Woke,
}

/// `topStatus` in `SidebarThreadRow`: what takes the time's place on the card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopStatus {
    pub label: &'static str,
    pub icon: StatusIcon,
    pub tone: Tone,
    /// `WorkingDuration` after the label, while working or waiting.
    pub duration: Option<String>,
}

pub fn top_status(t: &Thread, now_ms: i64) -> Option<TopStatus> {
    use ThreadStatus::*;
    let status = row_status(t);
    let s = |label, icon, tone| {
        Some(TopStatus {
            label,
            icon,
            tone,
            duration: None,
        })
    };
    match status {
        Connecting => s("Connecting", StatusIcon::Connection, Tone::Muted),
        Reconnecting => s("Reconnecting", StatusIcon::Connection, Tone::Muted),
        Offline => s("Offline", StatusIcon::Connection, Tone::Muted),
        Preparing | Running => Some(TopStatus {
            label: if status == Preparing {
                "Setting up"
            } else {
                "Working"
            },
            icon: StatusIcon::Working,
            tone: Tone::Info,
            // Upstream starts it at `resolveWorkingStartedAt` (the active run's start); the model
            // has the last activity, which is when the run was asked for.
            duration: Some(format_working_duration(now_ms - t.updated_at_ms)),
        }),
        Waiting => Some(TopStatus {
            label: "Waiting",
            icon: StatusIcon::Waiting,
            tone: Tone::Muted,
            duration: t
                .completed_at_ms
                .map(|at| format_working_duration(now_ms - at)),
        }),
        Approval => s("Approval", StatusIcon::Approval, Tone::Warning),
        NeedsInput => s("Input", StatusIcon::Input, Tone::Indigo),
        Request => s("Request", StatusIcon::Request, Tone::Guest),
        Limited => s("Limited", StatusIcon::Failed, Tone::Warning),
        Failed => s("Failed", StatusIcon::Failed, Tone::Error),
        Idle if is_woke(t, now_ms) => s("Woke", StatusIcon::Woke, Tone::Warning),
        Idle if has_unseen_completion(t) => s("Done", StatusIcon::Done, Tone::Success),
        Idle => None,
    }
}

/// `resolveSidebarRowAccessibility`'s label: title, status, project.
pub fn accessibility_label(title: &str, status: Option<&str>, project: Option<&str>) -> String {
    [Some(title), status, project]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// `compactSidebarTimeLabel`: "now" under a minute, then "5m", "3h", "2d".
pub fn compact_time(now_ms: i64, then_ms: i64) -> String {
    let mins = (now_ms - then_ms).max(0) / MIN;
    match mins {
        0 => "now".into(),
        m if m < 60 => format!("{m}m"),
        m if m < 60 * 24 => format!("{}h", m / 60),
        m => format!("{}d", m / (60 * 24)),
    }
}

/// `formatWorkingDurationLabel`: "42s", "5m", "1h 20m".
pub fn format_working_duration(elapsed_ms: i64) -> String {
    let seconds = elapsed_ms.max(0) / 1000;
    if seconds < 60 {
        return format!("{seconds}s");
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return format!("{minutes}m");
    }
    format!("{}h {}m", minutes / 60, minutes % 60)
}

/// `snoozeWakeLabel`: how long until a snoozed thread wakes, in clock minutes.
pub fn snooze_wake_label(until_ms: i64, now_ms: i64) -> String {
    if until_ms >= INDEFINITE_SNOOZE_MS {
        return "∞".into();
    }
    if until_ms <= now_ms {
        return "now".into();
    }
    let minutes = (until_ms.div_euclid(MIN) - now_ms.div_euclid(MIN)).max(1);
    if minutes < 60 {
        format!("{minutes}m")
    } else if minutes < 24 * 60 {
        format!("{}h", (minutes + 59) / 60)
    } else {
        format!("{}d", (minutes + 24 * 60 - 1) / (24 * 60))
    }
}

/// `deriveProjectIdentity`'s colour: the name (NFKC, trimmed, lowercased; `"project"` when
/// empty) folded with `index * 31 + codePoint` modulo the 18 project colours. Rust's standard
/// library has no NFKC; names whose only special forms are Latin are unaffected.
pub fn project_color_index(name: &str) -> usize {
    let mut seed = name.trim().to_lowercase();
    if seed.is_empty() {
        seed = "project".into();
    }
    seed.chars().fold(0usize, |index, glyph| {
        (index * 31 + glyph as usize) % 18
    })
}

/// `projectMonogram` for names in Latin letters and digits: the first word's initial, then the
/// first digit after it, else the last word's initial, else the first word's last letter.
/// Upstream also handles grapheme clusters and Brahmic conjuncts; this splits on `char`s.
pub fn project_monogram(name: &str) -> String {
    let words: Vec<Vec<char>> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.chars().collect())
        .collect();
    let Some(first_word) = words.first() else {
        return "PR".into();
    };
    let first = first_word[0];
    let second = first_word[1..]
        .iter()
        .copied()
        .find(|c| c.is_numeric())
        .or_else(|| {
            if words.len() > 1 {
                words.last().map(|w| w[0])
            } else {
                first_word.last().copied()
            }
        })
        .unwrap_or(first);
    let upper = |c: char| c.to_uppercase().next().unwrap_or(c);
    format!("{}{}", upper(first), upper(second))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ThreadStatus::*;

    fn thread(status: ThreadStatus) -> Thread {
        Thread {
            status,
            ..Thread::default()
        }
    }

    /// "settles a failure the user opened to ready, without showing Done".
    #[test]
    fn row_status_settles_a_failure_the_user_opened_to_ready_without_showing_done() {
        let failed = Thread {
            completed_at_ms: Some(10 * MIN),
            ..thread(Failed)
        };
        assert_eq!(row_status(&failed), Failed);
        let opened = Thread {
            last_visited_at_ms: Some(11 * MIN),
            ..failed.clone()
        };
        assert_eq!(row_status(&opened), Idle);
        assert!(!has_unseen_completion(&opened));
        // A runtime failure without a failed run has no date, so a visit cannot settle it.
        let undated = Thread {
            completed_at_ms: None,
            ..opened
        };
        assert_eq!(row_status(&undated), Failed);
    }

    /// "does not manufacture completed state without a client visit marker" and "shows
    /// completed when there is an unseen completion".
    #[test]
    fn unseen_completion_needs_a_visit_before_the_run_ended() {
        let done = Thread {
            completed_at_ms: Some(10 * MIN),
            ..thread(Idle)
        };
        assert!(!has_unseen_completion(&done));
        let before = Thread {
            last_visited_at_ms: Some(9 * MIN),
            ..done.clone()
        };
        assert!(has_unseen_completion(&before));
        assert_eq!(top_status(&before, 20 * MIN).map(|s| s.label), Some("Done"));
        let after = Thread {
            last_visited_at_ms: Some(11 * MIN),
            ..done
        };
        assert!(!has_unseen_completion(&after));
        assert_eq!(top_status(&after, 20 * MIN), None);
    }

    /// From "keeps usage-limit stops Limited and visible until the thread recovers".
    #[test]
    fn limited_threads_never_recede() {
        assert!(!should_recede(Limited, false, false, false, false));
    }

    #[test]
    fn recedes_work_in_progress_and_read_threads_only() {
        assert!(should_recede(Running, false, false, false, false));
        assert!(should_recede(Preparing, false, false, false, false));
        assert!(should_recede(Waiting, true, false, false, false));
        assert!(should_recede(Idle, false, false, false, false));
        assert!(!should_recede(Idle, true, false, false, false));
        assert!(!should_recede(Idle, false, true, false, false));
        assert!(!should_recede(Approval, true, false, false, false));
        assert!(!should_recede(NeedsInput, false, false, false, false));
        assert!(!should_recede(Request, false, false, false, false));
        assert!(!should_recede(Failed, false, false, false, false));
        assert!(!should_recede(Running, false, false, true, false));
        assert!(!should_recede(Running, false, false, false, true));
    }

    /// `threadSnoozed.test.ts` "reads a one-hour snooze as 1h on minute and live clocks".
    #[test]
    fn snooze_wake_label_counts_clock_minutes() {
        // Any minute-aligned instant works as the test's 12:00:00.
        let now = 29_597_040 * MIN;
        let s = |secs: i64| now + secs * 1000;
        let wake = s(3600 + 30);
        assert_eq!(snooze_wake_label(wake, now), "1h");
        assert_eq!(snooze_wake_label(wake, s(40)), "1h");
        assert_eq!(snooze_wake_label(s(3 * 3600 + 30), now), "3h");
        assert_eq!(snooze_wake_label(wake, s(60)), "59m");
        assert_eq!(snooze_wake_label(wake, s(3600 + 10)), "1m");
        assert_eq!(snooze_wake_label(wake, s(3600 + 30)), "now");
        assert_eq!(snooze_wake_label(INDEFINITE_SNOOZE_MS, now), "∞");
    }

    #[test]
    fn snoozed_threads_wake_on_their_timer_or_when_they_raise_a_hand() {
        let now = 100 * MIN;
        let snoozed = Thread {
            snoozed_until_ms: Some(now + MIN),
            ..thread(Idle)
        };
        assert!(effective_snoozed(&snoozed, now));
        assert_eq!(woke_at(&snoozed, now), None);
        let asks = Thread {
            status: Approval,
            ..snoozed.clone()
        };
        assert!(!effective_snoozed(&asks, now));
        let past = Thread {
            snoozed_until_ms: Some(now - MIN),
            ..snoozed
        };
        assert!(!effective_snoozed(&past, now));
        assert_eq!(woke_at(&past, now), Some(now - MIN));
        assert!(is_woke(&past, now));
        // "dismisses a wake at its timestamp without hiding a later wake"
        let seen = Thread {
            last_visited_at_ms: Some(now - MIN),
            ..past.clone()
        };
        assert!(!is_woke(&seen, now));
        assert!(!is_woke(
            &Thread {
                settled: true,
                ..past
            },
            now
        ));
    }

    #[test]
    fn statuses_read_like_upstream_cards() {
        let now = 100 * MIN;
        let at = |status| {
            top_status(
                &Thread {
                    updated_at_ms: now - 2 * MIN,
                    ..thread(status)
                },
                now,
            )
        };
        let working = at(Running).unwrap();
        assert_eq!(
            (working.label, working.duration.as_deref()),
            ("Working", Some("2m"))
        );
        assert_eq!(at(Preparing).unwrap().label, "Setting up");
        assert_eq!(at(NeedsInput).unwrap().label, "Input");
        assert_eq!(at(Approval).unwrap().tone, Tone::Warning);
        assert_eq!(at(Limited).unwrap().icon, StatusIcon::Failed);
        assert_eq!(at(Offline).unwrap().icon, StatusIcon::Connection);
        assert_eq!(at(Idle), None);
    }

    #[test]
    fn formats_times_like_upstream() {
        assert_eq!(compact_time(10 * MIN, 10 * MIN - 59_000), "now");
        assert_eq!(compact_time(100 * MIN, 60 * MIN), "40m");
        assert_eq!(compact_time(0, -26 * 60 * MIN), "1d");
        assert_eq!(format_working_duration(42_000), "42s");
        assert_eq!(format_working_duration(80 * MIN), "1h 20m");
    }

    #[test]
    fn accessibility_label_joins_title_status_and_project() {
        assert_eq!(
            accessibility_label("Fix it", Some("Working"), Some("acme-web")),
            "Fix it, Working, acme-web"
        );
        assert_eq!(accessibility_label("Fix it", None, None), "Fix it");
    }

    /// Cases from `packages/shared/src/projectMonogram.test.ts` that are plain Latin.
    #[test]
    fn monograms_take_two_initials() {
        assert_eq!(project_monogram("Paseo"), "PO");
        assert_eq!(project_monogram("OpenLess"), "OS");
        assert_eq!(project_monogram("Auto Monogram"), "AM");
        assert_eq!(project_monogram("web2 app"), "W2");
        assert_eq!(project_monogram("Caf\u{e9} \u{dc}n\u{ef}code"), "C\u{dc}");
        assert_eq!(project_monogram("\u{df}2"), "S2");
        assert_eq!(project_monogram("acme-web"), "AW");
        assert_eq!(project_monogram("  "), "PR");
    }

    #[test]
    fn project_colors_follow_the_name_hash() {
        assert_eq!(project_color_index("Paseo"), 2);
        assert_eq!(project_color_index("OpenLess"), 15);
        assert_eq!(project_color_index("web2 app"), 7);
        assert_eq!(project_color_index("  "), 15);
    }
}
