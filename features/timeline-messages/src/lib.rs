//! The conversation timeline. Upstream: `apps/web/src/components/chat/MessagesTimeline.tsx`,
//! `TimelineUserMessageRow.tsx`, `TimelineAssistantRows.tsx` and `TimelineRowParts.tsx` at
//! `UPSTREAM`. Message bodies render as Markdown through [`markdown`] (upstream `ChatMarkdown`),
//! styled after the `.chat-markdown` rules; the work between messages draws through [`work`]
//! (upstream `WorkLog.tsx`, `TimelineWorkGroupRows.tsx`, `TimelineWorkEntryRow.tsx`); a pending
//! approval draws through [`approval`] (upstream `TimelinePendingApprovalRow.tsx`). Attachments,
//! timestamps, message actions, run states and folds land with their own cards. A running turn's
//! "Working for …" row draws through [`working`].

mod approval;
mod icons;
mod markdown;
mod rows;
mod scenes;
mod work;
mod working;

use std::rc::Rc;

use rune::{Cx, El, GrowthSpec, ScrollSpec, col, el, text};
use t3_kernel::{AppState, Feature, Region, View};
use t3_ui::{Palette, palette, type_scale};

pub const FEATURES: &[Feature] = &[Feature {
    id: "timeline-messages",
    region: Region::Timeline,
    order: 0,
    view,
}];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("timeline-messages-default", |_| {}),
    ("timeline-messages-empty", scenes::empty),
    ("timeline-messages-long-text", scenes::long_text),
    ("timeline-messages-many", scenes::many),
    ("timeline-work-log-default", scenes::work_default),
    ("timeline-work-log-expanded", scenes::work_expanded),
    ("timeline-work-log-live", scenes::work_live),
    ("timeline-work-log-live-thought", scenes::work_live_thought),
    ("timeline-work-log-entry-detail", scenes::work_entry_detail),
    ("timeline-work-log-error", scenes::work_error),
    ("timeline-work-log-light", scenes::work_light),
    ("timeline-markdown-default", scenes::markdown_default),
    ("timeline-markdown-light", scenes::markdown_light),
    ("timeline-markdown-headings", scenes::markdown_headings),
    ("timeline-markdown-lists", scenes::markdown_lists),
    ("timeline-markdown-code", scenes::markdown_code),
    ("timeline-markdown-table", scenes::markdown_table),
    ("timeline-markdown-links", scenes::markdown_links),
    ("timeline-markdown-inline", scenes::markdown_inline),
    ("timeline-markdown-user", scenes::markdown_user),
    ("timeline-markdown-empty", scenes::markdown_empty),
    ("timeline-markdown-long-text", scenes::markdown_long_text),
    ("timeline-markdown-many", scenes::markdown_many),
    ("timeline-approval-default", scenes::approval_default),
    ("timeline-approval-empty", scenes::approval_empty),
    ("timeline-approval-long-text", scenes::approval_long_text),
    ("timeline-approval-cut-text", scenes::approval_cut_text),
    ("timeline-approval-many", scenes::approval_many),
    ("timeline-approval-app-access", scenes::approval_app_access),
    (
        "timeline-approval-provider-gone",
        scenes::approval_provider_gone,
    ),
    ("timeline-approval-menu", scenes::approval_menu),
    ("timeline-approval-light", scenes::approval_light),
    ("timeline-working-default", scenes::working_default),
    ("timeline-working-finished", scenes::working_finished),
    ("timeline-working-light", scenes::working_light),
    (
        "timeline-working-unknown-start",
        scenes::working_unknown_start,
    ),
];

/// UI state only this feature uses.
#[derive(Default)]
pub struct MarkdownState {
    /// Code block keys (`message/block`, see [`markdown::code_key`]) the reader unwrapped.
    /// Upstream's word-wrap setting defaults to on, so a key here is the exception.
    pub unwrapped: Vec<String>,
}

/// `chat-content-lane` max-width: upstream `--chat-content-max-width: 46rem`.
pub(crate) const LANE_MAX: f32 = 736.0;
/// Upstream `TIMELINE_LIST_HEADER` / footer: `h-3 sm:h-4`; the desktop window is past `sm`.
const LIST_EDGE: f32 = 16.0;
/// Upstream `.messages-timeline-scroll` `padding-inline`: `3rem` past `sm`, `0.75rem` below.
const LANE_INSET: f32 = 48.0;
const LANE_INSET_NARROW: f32 = 12.0;
/// Upstream `<LegendList estimatedItemSize={90}>`.
const ROW_ESTIMATE: f32 = 90.0;
/// Upstream `max-w-[80%]` on the user bubble.
const BUBBLE_MAX_FRACTION: f32 = 0.8;

fn view(s: &AppState, cx: &mut Cx<AppState>) -> Option<View> {
    // Upstream draws the "start a conversation" screen instead when no thread is open.
    s.selected_thread()?;
    let p = palette(s.dark);
    // One list for messages and the work between them, as upstream's timeline items are.
    let items = Rc::new(working::rows(s));
    if items.is_empty() {
        return Some(empty_state(&p));
    }
    let viewport_w = cx
        .layout_size("timeline-messages/scroll")
        .map(|[w, _]| w)
        .unwrap_or(LANE_MAX + LANE_INSET * 2.0);
    let inset = if viewport_w >= 640.0 {
        LANE_INSET
    } else {
        LANE_INSET_NARROW
    };
    let lane_w = (viewport_w - inset * 2.0).clamp(0.0, LANE_MAX);
    let bubble_max = lane_w * BUBBLE_MAX_FRACTION;

    let keys = items.clone();
    let build = items.clone();
    let list = col()
        .key("timeline-messages/list")
        .w_full()
        .growth(GrowthSpec::default())
        .selection_group(true)
        .virtual_rows(
            items.len(),
            ROW_ESTIMATE,
            move |s: &AppState, i| std::borrow::Cow::Owned(keys[i].key(s)),
            move |s: &AppState, i| match &build[i] {
                working::Row::Item(item) => rows::timeline_row(s, item, bubble_max, lane_w),
                working::Row::Working(started) => working::working_row(s, *started),
            },
        );

    let mut root = col()
        .key("timeline-messages")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            col()
                .key("timeline-messages/scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(inset)
                .scroll(ScrollSpec::stick_bottom())
                .child(
                    col()
                        .key("timeline-messages/content")
                        .w_full()
                        .child(el().key("timeline-messages/header").w_full().h(LIST_EDGE))
                        .child(list)
                        .child(el().key("timeline-messages/footer").w_full().h(LIST_EDGE)),
                ),
        );
    // An open approval menu hangs off a row inside the scrolling list; it is drawn at the root
    // so the scroll viewport cannot clip it.
    if let Some(popup) = approval::popup(s, &p) {
        root = root.child(popup);
    }
    Some(root)
}

/// Upstream `showsEmptyState`: the list is empty and nothing else fills it.
fn empty_state(p: &Palette) -> El {
    col()
        .key("timeline-messages")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .child(
            text("Send a message to start the conversation.")
                .font(type_scale::SM)
                .color(p.muted_fg),
        )
}
