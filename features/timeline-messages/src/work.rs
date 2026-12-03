//! Work-log rows: the tool calls, commands, reads, edits and reasoning between messages.
//! Upstream: `apps/web/src/components/chat/WorkLog.tsx`, `TimelineWorkGroupRows.tsx`,
//! `TimelineWorkEntryRow.tsx` and `TimelineToolActivityIcon.tsx` at `UPSTREAM`, drawing the
//! entries `presentation.ts` (ported into `t3-kernel::model::work_log`) already summarised.
//!
//! One kernel [`WorkGroup`] is one timeline row here: a single finished entry, a live run's
//! latest entry, or a collapsible summary header. Opening a header lists its entries in place,
//! and opening an entry shows the output, command or reasoning it holds — upstream splits the
//! same rows across several virtual items instead.
//!
//! Not here yet: timestamps, hover-only actions and the live shimmer/text shine (their cards or
//! tokens are missing); the group's `pb-*` spacing follows upstream's `WorkLogBlock`.

use rune::{Color, El, ScrollSpec, col, el, icon, row, text};
use t3_kernel::{
    AppState, WorkEntry, WorkGroup, WorkItemKind, WorkShape, WorkStatus, WorkTone,
    live_thought_line,
};
use t3_ui::{Palette, icons as shared_icons, palette, type_scale};

use crate::LANE_MAX;
use crate::icons;
use crate::markdown;

/// `WorkLogLine`'s `min-h-6`.
const LINE_MIN_H: f32 = 24.0;
/// `text-sm leading-relaxed` (1.625 × 14). t3-ui's `type_scale::SM` is `leading-5`.
// TODO(t3-ui): text-sm leading-relaxed
const LINE_HEIGHT: f32 = 22.75;
/// `useRowClassName`'s `px-0.5`.
const ROW_PAD_X: f32 = 2.0;
/// `useRowClassName`'s standalone `py-0.5`; grouped rows have `py-0`.
const ROW_PAD_Y: f32 = 2.0;
/// `WorkLogLine`'s icon cell (`w-6`) and the `gap-1.5` beside it.
const ICON_BOX: f32 = 24.0;
/// `size-4` marks inside the 24 pt cell.
const ICON_SIZE: f32 = 16.0;
/// `gap-1.5`.
const ROW_GAP: f32 = 6.0;
/// `rounded-md`.
const ROW_RADIUS: f32 = 6.0;
/// `WorkLogBlock` standalone `pb-2`.
const STANDALONE_PB: f32 = 8.0;
/// `WorkLogBlock` group-content `pb-1`, and `WorkLogDetails kind="panel"`'s `pb-2`.
const GROUP_PB: f32 = 4.0;
/// `toolCallExpandedBodyClassName`'s `max-h-64`.
const TOOL_BODY_MAX_H: f32 = 256.0;
/// `WorkLogDetails kind="text"`'s `max-h-96`.
const THOUGHT_MAX_H: f32 = 384.0;
/// `WorkLogDetails`'s `ms-7` / `px-0.5`, measured to the detail's text.
const DETAIL_INSET: f32 = 30.0;
/// `text-foreground/[calc(90%+contrast-boost/10)]` for a non-tool entry's label.
const INFO_INK_ALPHA: f32 = 0.8;

/// UI state this feature adds for the work log: which group headers and which entries are open.
/// Upstream keeps both in `expandedWorkGroupIds` / `expandedEntries`.
#[derive(Default)]
pub struct WorkLogState {
    pub expanded_groups: Vec<String>,
    pub expanded_entries: Vec<String>,
}

fn contains(list: &[String], id: &str) -> bool {
    list.iter().any(|entry| entry == id)
}

fn toggle(list: &mut Vec<String>, id: &str) {
    match list.iter().position(|entry| entry == id) {
        Some(at) => {
            list.remove(at);
        }
        None => list.push(id.to_owned()),
    }
}

pub(crate) fn group_open(s: &AppState, id: &str) -> bool {
    s.slots
        .get::<WorkLogState>()
        .is_some_and(|state| contains(&state.expanded_groups, id))
}

fn entry_open(s: &AppState, id: &str) -> bool {
    s.slots
        .get::<WorkLogState>()
        .is_some_and(|state| contains(&state.expanded_entries, id))
}

/// `failedToolIconClassName` (`text-tool-error-icon/40`): light is `--error`, dark `#fca5a5`.
fn failed_icon_ink(p: &Palette) -> Color {
    // TODO(t3-ui): --tool-error-icon (light: --error, dark: #fca5a5) at 40%.
    let base = if p.dark { p.error_fg } else { p.error };
    base.alpha(0.4)
}

/// One [`WorkGroup`] as a timeline row inside the chat lane (`chat-content-lane`).
pub(crate) fn group_row(s: &AppState, group: &WorkGroup, lane_w: f32) -> El {
    let p = palette(s.dark);
    let open = !matches!(group.shape, WorkShape::Single) && group_open(s, &group.id);
    let inner = match group.shape {
        WorkShape::Single => {
            let index = group.entries.first().copied();
            let body = index
                .and_then(|i| s.model.work_log.get(i))
                .map(|entry| {
                    if entry.kind == WorkItemKind::Error && entry.status == WorkStatus::Failed {
                        error_row(&p, entry)
                    } else {
                        // `WorkGroupSection` wraps standalone entries in `section aria-label="Activity"`.
                        col()
                            .role("group")
                            .label("Activity")
                            .w_full()
                            .child(entry_row(s, &p, entry, &group.label, false, lane_w))
                    }
                })
                .unwrap_or_else(|| el());
            col().w_full().child(body)
        }
        WorkShape::Live { latest } => live_row(s, &p, group, latest, open, lane_w),
        WorkShape::Collapsible => {
            col()
                .w_full()
                .child(group_header(&p, group, open))
                .child(if open {
                    entry_list(s, &p, group, lane_w)
                } else {
                    el().h(0.0)
                })
        }
    };
    // `WorkLogBlock`: a standalone row keeps `pb-2`; an open group's entries end with `pb-1`.
    let pb = if open { GROUP_PB } else { STANDALONE_PB };
    col()
        .w_full()
        .items_center()
        .child(col().w_full().max_w(LANE_MAX).pb(pb).child(inner))
}

/// The `WorkLogLine` every row shares: a 24 pt icon cell, the label, and whatever trails it.
fn line(mark: &'static rune::Icon, ink: Color, label: El, failed: bool) -> El {
    let mut icon_cell = el()
        .w(ICON_BOX)
        .h(ICON_BOX)
        .center()
        .child(icon(mark, ICON_SIZE).color(ink));
    if failed {
        icon_cell = icon_cell.role("img").label("Tool call failed");
    }
    row()
        .w_full()
        .min_h(LINE_MIN_H)
        .gap(ROW_GAP)
        .items_center()
        .child(icon_cell)
        .child(label)
}

/// The label column: `min-w-0 flex-1 text-secondary-label`, one line, cut with an ellipsis.
fn label_text(label: &str, ink: Color) -> El {
    text(label)
        .min_w(0.0)
        .grow(1.0)
        .font(type_scale::SM.lh(LINE_HEIGHT))
        .color(ink)
        .truncate()
}

/// `WorkLogButton`'s `rounded-md px-0.5` and the standalone `py-0.5`.
fn pressable_row() -> El {
    col()
        .w_full()
        .px(ROW_PAD_X)
        .radius(ROW_RADIUS)
        .focusable(true)
        .press_on_return()
        .role("button")
}

/// The `work-toggle` header: the group summary with its icon, toggling the entries.
fn group_header(p: &Palette, group: &WorkGroup, open: bool) -> El {
    let id = group.id.clone();
    let label = if group.failed {
        format!("{}, tool call failed", group.label)
    } else {
        group.label.clone()
    };
    pressable_row()
        .key(format!("work/{}/header", group.id))
        .py(ROW_PAD_Y)
        .label(label)
        .expanded(open)
        .on_press(move |s: &mut AppState| {
            toggle(&mut s.slots.get_mut::<WorkLogState>().expanded_groups, &id);
        })
        .child(line(
            icons::work_icon(group.icon),
            p.muted_fg,
            label_text(&group.label, p.secondary_label),
            false,
        ))
}

/// The expanded group's entries (`WorkLogList`: a plain column, rows with `py-0`), each able to
/// open its own detail (`expandedEntries`).
fn entry_list(s: &AppState, p: &Palette, group: &WorkGroup, lane_w: f32) -> El {
    let mut list = col().key(format!("work/{}/entries", group.id)).w_full();
    for &index in &group.entries {
        if let Some(entry) = s.model.work_log.get(index) {
            list = list.child(entry_row(s, p, entry, &row_label(entry), true, lane_w));
        }
    }
    list
}

/// `workEntryDisplayLabel` for a reasoning entry inside a group: its flattened thought, not the
/// generic "Thinking" label ([`live_thought_line`] is upstream's `preview` flattening here).
fn row_label(entry: &WorkEntry) -> String {
    if entry.kind == WorkItemKind::Reasoning {
        entry
            .detail
            .as_deref()
            .map(live_thought_line)
            .filter(|line| !line.is_empty())
            .unwrap_or_else(|| entry.label.clone())
    } else {
        entry.label.clone()
    }
}

/// The `work-live` row: the latest running entry, with the group's latest thought above it while
/// the run has one (`LiveWorkEntryTimelineRow`). The whole row toggles the group.
fn live_row(
    s: &AppState,
    p: &Palette,
    group: &WorkGroup,
    latest: usize,
    open: bool,
    lane_w: f32,
) -> El {
    let Some(entry) = s.model.work_log.get(latest) else {
        return el();
    };
    let id = group.id.clone();
    let thought = group.entries.iter().rev().find_map(|&i| {
        let candidate = s.model.work_log.get(i)?;
        if candidate.kind == WorkItemKind::Reasoning
            && candidate
                .detail
                .as_deref()
                .is_some_and(|d| !d.trim().is_empty())
        {
            Some(candidate)
        } else {
            None
        }
    });
    let thought_line = thought
        .and_then(|t| t.detail.as_deref())
        .map(live_thought_line)
        .filter(|line| !line.is_empty());
    // `liveWorkEntryLabel`: a reasoning entry reads "Thinking" while it runs; the group's
    // `label` is its flattened text, shown above as the thought line instead.
    let label = if entry.kind == WorkItemKind::Reasoning {
        "Thinking".to_owned()
    } else {
        group.label.clone()
    };
    let ink = if entry.shows_failure() {
        failed_icon_ink(p)
    } else if entry.tone == WorkTone::Error {
        p.fg.alpha(0.92)
    } else {
        p.muted_fg
    };

    let mut body = col().key(format!("work/{}/live", group.id)).w_full();
    // `row.thought && !row.expanded`: the thought line stands in for the entries while closed.
    if !open && let Some(text_value) = &thought_line {
        body = body.child(thought_row(p, text_value));
    }
    body = body.child(line(
        icons::work_icon(entry.icon),
        ink,
        label_text(&label, p.secondary_label),
        entry.shows_failure(),
    ));
    let header = col()
        .key(format!("work/{}/live-toggle", group.id))
        .w_full()
        .px(ROW_PAD_X)
        .py(ROW_PAD_Y)
        .radius(ROW_RADIUS)
        .focusable(true)
        .press_on_return()
        .role("button")
        .label(label.clone())
        .expanded(open)
        .on_press(move |s: &mut AppState| {
            toggle(&mut s.slots.get_mut::<WorkLogState>().expanded_groups, &id);
        })
        .child(body);
    let mut rows = col().w_full().child(header);
    if open {
        rows = rows.child(entry_list(s, p, group, lane_w));
    }
    rows
}

/// `LiveWorkEntryTimelineRow`'s thought line: a brain mark and up to four wrapped lines.
fn thought_row(p: &Palette, line: &str) -> El {
    row()
        .key("work/live-thought")
        .w_full()
        .gap(ROW_GAP)
        .items_start()
        .child(
            el().w(ICON_BOX)
                .h(ICON_BOX)
                .center()
                .child(icon(&icons::BRAIN, ICON_SIZE).color(p.muted_fg)),
        )
        .child(
            text(line)
                .min_w(0.0)
                .grow(1.0)
                .font(type_scale::SM.lh(LINE_HEIGHT))
                .color(p.secondary_label)
                .wrap_anywhere()
                .max_lines(4),
        )
}

/// A finished entry row (`SimpleWorkEntryRow` → `WorkLogRow`): icon, one-line label, a chevron,
/// and the entry's detail when opened. `grouped` rows sit in an open group (`py-0`).
fn entry_row(
    s: &AppState,
    p: &Palette,
    entry: &WorkEntry,
    label: &str,
    grouped: bool,
    lane_w: f32,
) -> El {
    let open = entry_open(s, &entry.id);
    let id = entry.id.clone();
    let failed = entry.shows_failure();
    let icon_ink = if failed {
        failed_icon_ink(p)
    } else if entry.tone == WorkTone::Error {
        p.fg.alpha(0.92)
    } else {
        p.muted_fg
    };
    let heading = if entry.is_tool_like() {
        p.secondary_label
    } else {
        p.fg.alpha(INFO_INK_ALPHA)
    };
    let chevron = if open {
        &icons::CHEVRON_DOWN
    } else {
        &icons::CHEVRON_RIGHT
    };
    let header = line(
        icons::work_icon(entry.icon),
        icon_ink,
        label_text(label, heading),
        failed,
    )
    .child(
        el().key("work/entry-chevron")
            .w(ICON_SIZE)
            .h(ICON_SIZE)
            .center()
            .child(icon(chevron, 12.0).color(p.muted_fg.alpha(0.7))),
    );
    let mut body = col()
        .key(format!("work/{}/row", entry.id))
        .w_full()
        .px(ROW_PAD_X)
        .radius(ROW_RADIUS)
        .child(
            col()
                .key(format!("work/{}/toggle", entry.id))
                .w_full()
                .py(if grouped { 0.0 } else { ROW_PAD_Y })
                .focusable(true)
                .press_on_return()
                .role("button")
                .label(label)
                .expanded(open)
                .on_press(move |s: &mut AppState| {
                    toggle(&mut s.slots.get_mut::<WorkLogState>().expanded_entries, &id);
                })
                .child(header),
        );
    if open {
        body = body.child(entry_detail(s, p, entry, label, lane_w));
    }
    body
}

/// What an entry opens to: reasoning as Markdown (`ReasoningTraceContent`), anything else as the
/// plain command/output/files block (`buildToolCallExpandedBody` in `WorkLogDetails kind="panel"`).
fn entry_detail(s: &AppState, p: &Palette, entry: &WorkEntry, label: &str, lane_w: f32) -> El {
    if entry.kind == WorkItemKind::Reasoning {
        let source = entry.detail.as_deref().unwrap_or("");
        return col()
            .key(format!("work/{}/detail", entry.id))
            .ml(DETAIL_INSET - ROW_PAD_X)
            .max_h(THOUGHT_MAX_H)
            .scroll(ScrollSpec::default())
            .px(ROW_PAD_X)
            .py(ROW_PAD_Y)
            .child(markdown::body(
                s,
                p,
                &format!("work/{}", entry.id),
                source,
                (lane_w - DETAIL_INSET - ROW_PAD_X).max(0.0),
                false,
            ));
    }
    let body = expanded_body(entry, label);
    if body.is_empty() {
        return el().h(0.0);
    }
    col()
        .key(format!("work/{}/detail", entry.id))
        .ml(4.0)
        .mt(2.0)
        .mb(6.0)
        .pb(STANDALONE_PB)
        .child(
            col()
                .max_h(TOOL_BODY_MAX_H)
                .scroll(ScrollSpec::default())
                .child(
                    // TODO(t3-ui): text-(length:--font-size-code) leading-relaxed.
                    text(body)
                        .w_full()
                        .font(type_scale::CODE)
                        .color(p.secondary_label)
                        .wrap_anywhere()
                        .selectable(true),
                ),
        )
}

/// Upstream `buildToolCallExpandedBody`: the command (when it says more than the label), the
/// output/detail, then the changed files, each block once.
fn expanded_body(entry: &WorkEntry, label: &str) -> String {
    let mut blocks: Vec<String> = Vec::new();
    let mut seen: Vec<String> = vec![label.trim().to_owned()];
    let mut add = |value: &str| {
        let value = value.trim();
        if value.is_empty() || seen.iter().any(|shown| shown == value) {
            return;
        }
        seen.push(value.to_owned());
        blocks.push(value.to_owned());
    };
    if let Some(command) = entry.command.as_deref() {
        add(command);
    }
    if let Some(detail) = entry.detail.as_deref() {
        add(detail);
    }
    if !entry.changed_files.is_empty() {
        add(&entry.changed_files.join("\n"));
    }
    blocks.join("\n\n")
}

/// A failed error entry (`item.type === "error" && item.status === "failed"`): a destructive
/// heading with the failure text below it, always open.
fn error_row(p: &Palette, entry: &WorkEntry) -> El {
    let mut body = col()
        .key(format!("work/{}/error", entry.id))
        .w_full()
        .px(ROW_PAD_X)
        .py(ROW_PAD_Y)
        .child(
            row()
                .w_full()
                .gap(ROW_GAP)
                .items_start()
                .child(
                    el().w(ICON_BOX)
                        .h(ICON_BOX)
                        .center()
                        .child(icon(&shared_icons::CIRCLE_ALERT, ICON_SIZE).color(p.destructive)),
                )
                .child(
                    text(entry.label.clone())
                        .min_w(0.0)
                        .grow(1.0)
                        .font(type_scale::SM_MEDIUM.lh(LINE_HEIGHT))
                        .color(p.destructive)
                        .wrap_anywhere(),
                ),
        );
    if let Some(detail) = entry.detail.as_deref().filter(|d| !d.trim().is_empty()) {
        body = body.child(
            col()
                .key("work/error-detail")
                .ml(DETAIL_INSET - ROW_PAD_X)
                .py(ROW_PAD_Y)
                .child(
                    text(detail.trim().to_owned())
                        .w_full()
                        .font(type_scale::SM.lh(LINE_HEIGHT))
                        .color(p.fg.alpha(INFO_INK_ALPHA))
                        .wrap_anywhere()
                        .selectable(true),
                ),
        );
    }
    body
}
