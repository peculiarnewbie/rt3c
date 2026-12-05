//! The running turn's "Working for 2m 0s" row above the reply, with its divider under it.
//!
//! Upstream at `UPSTREAM`: `WorkingTimelineRow` and `WorkingTimer` in
//! `apps/web/src/components/chat/TimelineWorkGroupRows.tsx` (the timer from
//! `TimelineWorkGroupRows.logic.ts`, see [`t3_kernel::format_working_timer`]), its place from
//! `deriveMessagesTimelineRows` (`MessagesTimeline.logic.ts`, `appendWorkingRow` at
//! `activeTurnHeaderIndex`) and its `pb-1.5` from `TimelineRowContent` in `MessagesTimeline.tsx`.
//!
//! The timer reads `Model::now_ms`, which the live runtime moves on once a second while the
//! turn runs (upstream `tickTextContent`); nothing animates here. Not ported: the compacting and
//! worktree-setup labels with their shimmer, and the background worktree-setup chip.

use rune::{El, TextStyle, col, row, text};
use t3_kernel::{AppState, TimelineItem, active_turn_header_index, format_working_timer};
use t3_ui::{palette, type_scale};

use crate::LANE_MAX;

/// `pb-1.5` under a working row (`TimelineRowContent`).
const ROW_PB: f32 = 6.0;
/// `pt-1` above the label line.
const LINE_PT: f32 = 4.0;
/// `pb-2` between the label line and the divider.
const LINE_PB: f32 = 8.0;
/// `h-6` label line.
const LINE_H: f32 = 24.0;
/// `px-1` around the label.
const LINE_PX: f32 = 4.0;

/// One row of the list: the timeline's own, or the working row.
pub(crate) enum Row {
    Item(TimelineItem),
    /// When the turn started, if known (upstream `row.createdAt`).
    Working(Option<i64>),
}

impl Row {
    /// A stable key for `virtual_rows`; upstream's working row id is `working-indicator-row`.
    pub(crate) fn key(&self, s: &AppState) -> String {
        match self {
            Row::Item(item) => item.key(&s.model),
            Row::Working(_) => "working-indicator-row".into(),
        }
    }
}

/// The open thread's timeline rows, with the working row at the running turn's head.
pub(crate) fn rows(s: &AppState) -> Vec<Row> {
    let items = s.model.timeline();
    let running = s
        .selected_thread()
        .and_then(|id| s.model.thread(id))
        .filter(|t| t.turn_running());
    let at = running.map(|_| active_turn_header_index(&s.model, &items));
    let mut rows: Vec<Row> = items.into_iter().map(Row::Item).collect();
    if let (Some(thread), Some(at)) = (running, at) {
        rows.insert(at, Row::Working(thread.turn_started_at_ms));
    }
    rows
}

/// Upstream `tabular-nums`, so the ticking seconds hold their width.
fn tnum(style: TextStyle) -> TextStyle {
    TextStyle {
        features: "'tnum' 1",
        ..style
    }
}

/// `border-b border-border/60 pb-2 pt-1` around `flex h-6 items-baseline px-1 text-sm
/// leading-relaxed text-muted-foreground tabular-nums`.
pub(crate) fn working_row(s: &AppState, started_at_ms: Option<i64>) -> El {
    let p = palette(s.dark);
    let label = match started_at_ms {
        Some(at) => format!("Working for {}", format_working_timer(at, s.model.now_ms)),
        None => "Working...".into(),
    };
    col()
        .w_full()
        .items_center()
        .role("status")
        .label(label.clone())
        .child(
            col().w_full().max_w(LANE_MAX).pb(ROW_PB).child(
                col()
                    .w_full()
                    .pt(LINE_PT)
                    .pb(LINE_PB)
                    .border_sides([0.0, 0.0, 1.0, 0.0], p.border_60)
                    .border_layout()
                    .child(row().w_full().h(LINE_H).px(LINE_PX).items_center().child(
                        // TODO(t3-ui): text-sm leading-relaxed (22.75px line box)
                        text(label).font(tnum(type_scale::SM)).color(p.muted_fg),
                    )),
            ),
        )
}
