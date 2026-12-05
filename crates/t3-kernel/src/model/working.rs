//! The running turn's "Working for …" row: whether it shows, where it goes and what its timer
//! says.
//!
//! Upstream at `UPSTREAM`:
//! - `formatDuration` in `packages/shared/src/orchestrationTimingCopy.ts` (cases from
//!   `orchestrationTiming.test.ts`);
//! - `formatWorkingTimerNow` in `apps/web/src/components/chat/TimelineWorkGroupRows.logic.ts`;
//! - `deriveTimelineWorking` (`ChatView.logic.ts`) with `derivePhase` (`ChatView.tsx`), and the
//!   working row's place, `activeTurnHeaderIndex` with `timelineEntryStartsResponse`, in
//!   `apps/web/src/components/chat/MessagesTimeline.logic.ts`.

use super::{MessageRole, Model, Thread, ThreadStatus, TimelineItem, WorkItemKind};

impl Thread {
    /// Upstream `isWorking` for the open thread: its run is queued, starting, preparing, running
    /// or waiting. A run with a known start counts too, as upstream's phase follows the runtime
    /// (still running while it asks for approval or input), which [`ThreadStatus`] sums up
    /// as the request.
    pub fn turn_running(&self) -> bool {
        self.turn_started_at_ms.is_some()
            || matches!(
                self.status,
                ThreadStatus::Running | ThreadStatus::Preparing | ThreadStatus::Waiting
            )
    }
}

/// Upstream `timelineEntryStartsResponse`: a user's message, or a notification, starts the
/// agent's response. (Upstream leaves out steers, which `Message` does not mark yet.)
fn starts_response(model: &Model, item: &TimelineItem) -> bool {
    match item {
        TimelineItem::Message(i) => model.messages[*i].role == MessageRole::User,
        TimelineItem::Work(group) => group
            .entries
            .iter()
            .any(|&e| model.work_log[e].kind == WorkItemKind::Notification),
        TimelineItem::Approval(_) => false,
    }
}

/// Where the running turn's working row goes among `items` (from [`Model::timeline`]): right
/// after the last row that starts a response, so above the reply (upstream
/// `activeTurnHeaderIndex`). `0` when nothing has started one.
pub fn active_turn_header_index(model: &Model, items: &[TimelineItem]) -> usize {
    items
        .iter()
        .rposition(|item| starts_response(model, item))
        .map_or(0, |i| i + 1)
}

/// Upstream `formatDuration`: `850ms`, `1.5s`, `59s`, `12m 16s`, `1h 1m 0s`, `1h`.
pub fn format_duration(duration_ms: f64) -> String {
    if !duration_ms.is_finite() || duration_ms < 0.0 {
        return "0ms".into();
    }
    if duration_ms < 1_000.0 {
        return format!("{}ms", duration_ms.round().max(1.0) as i64);
    }
    if duration_ms < 10_000.0 {
        // `Math.round(ms / 100) / 10`, printed as JavaScript prints a number.
        let tenths = (duration_ms / 100.0).round() as i64;
        return match tenths % 10 {
            0 => format!("{}s", tenths / 10),
            frac => format!("{}.{frac}s", tenths / 10),
        };
    }
    let total = (duration_ms / 1_000.0).round() as i64;
    // Choose the unit after rounding so 59.5 seconds never renders as "60s".
    if total < 60 {
        return format!("{total}s");
    }
    let (hours, minutes, seconds) = (total / 3_600, total % 3_600 / 60, total % 60);
    if hours == 0 {
        format!("{minutes}m {seconds}s")
    } else if minutes > 0 {
        format!("{hours}h {minutes}m {seconds}s")
    } else if seconds > 0 {
        format!("{hours}h {seconds}s")
    } else {
        format!("{hours}h")
    }
}

/// Upstream `formatWorkingTimerNow`: whole seconds since `started_at_ms`, as `42s` under a
/// minute and [`format_duration`] after (`2m 0s`). A start in the future reads `0s`.
/// (Upstream also shifts `now` onto the server's clock; `Model::now_ms` is the local clock.)
pub fn format_working_timer(started_at_ms: i64, now_ms: i64) -> String {
    let seconds = (now_ms - started_at_ms).max(0) / 1_000;
    if seconds < 60 {
        return format!("{seconds}s");
    }
    format_duration((seconds * 1_000) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Message, WorkEntry};

    /// `orchestrationTiming.test.ts`'s `formatDuration` cases.
    #[test]
    fn formats_durations_as_upstream() {
        for (ms, expected) in [
            (59_000.0, "59s"),
            (59_500.0, "1m 0s"),
            (60_000.0, "1m 0s"),
            (720_000.0, "12m 0s"),
            (736_000.0, "12m 16s"),
            (3_600_000.0, "1h"),
            (3_660_000.0, "1h 1m 0s"),
        ] {
            assert_eq!(format_duration(ms), expected, "{ms} ms");
        }
    }

    #[test]
    fn formats_short_and_odd_durations() {
        assert_eq!(format_duration(-1.0), "0ms");
        assert_eq!(format_duration(f64::NAN), "0ms");
        assert_eq!(format_duration(0.2), "1ms");
        assert_eq!(format_duration(850.0), "850ms");
        assert_eq!(format_duration(1_000.0), "1s");
        assert_eq!(format_duration(1_540.0), "1.5s");
        assert_eq!(format_duration(9_960.0), "10s");
        assert_eq!(format_duration(3_605_000.0), "1h 5s");
    }

    #[test]
    fn working_timer_counts_whole_seconds() {
        let start = 1_000_000;
        assert_eq!(format_working_timer(start, start), "0s");
        assert_eq!(format_working_timer(start, start - 5_000), "0s");
        assert_eq!(format_working_timer(start, start + 59_999), "59s");
        assert_eq!(format_working_timer(start, start + 60_000), "1m 0s");
        assert_eq!(format_working_timer(start, start + 120_900), "2m 0s");
        assert_eq!(format_working_timer(start, start + 3_600_000), "1h");
    }

    fn message(id: &str, role: MessageRole) -> Message {
        Message {
            id: id.into(),
            role,
            text: id.into(),
        }
    }

    #[test]
    fn working_row_goes_after_the_last_response_start() {
        let mut model = Model {
            messages: vec![
                message("q1", MessageRole::User),
                message("a1", MessageRole::Assistant),
                message("q2", MessageRole::User),
                message("a2", MessageRole::Assistant),
            ],
            ..Model::default()
        };
        let items = model.timeline();
        assert_eq!(active_turn_header_index(&model, &items), 3);

        model.work_log.push(WorkEntry {
            id: "n".into(),
            kind: WorkItemKind::Notification,
            label: "Build finished".into(),
            after_message: Some("a2".into()),
            ..WorkEntry::default()
        });
        let items = model.timeline();
        assert_eq!(active_turn_header_index(&model, &items), 5);

        let empty = Model::default();
        assert_eq!(active_turn_header_index(&empty, &[]), 0);
    }

    #[test]
    fn a_turn_runs_while_its_run_does() {
        let mut thread = Thread::default();
        assert!(!thread.turn_running());
        thread.status = ThreadStatus::Waiting;
        assert!(thread.turn_running());
        thread.status = ThreadStatus::Approval;
        assert!(!thread.turn_running());
        thread.turn_started_at_ms = Some(0);
        assert!(thread.turn_running());
    }
}
