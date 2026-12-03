//! The conversation timeline. Upstream: `apps/web/src/components/chat/MessagesTimeline.tsx`,
//! `TimelineUserMessageRow.tsx`, `TimelineAssistantRows.tsx` and `TimelineRowParts.tsx` at
//! `UPSTREAM`. Message bodies render as Markdown through [`markdown`] (upstream `ChatMarkdown`),
//! styled after the `.chat-markdown` rules; attachments, timestamps, message actions, run states
//! and folds land with their own cards.

mod icons;
mod markdown;
mod rows;
mod scenes;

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
    if s.model.messages.is_empty() {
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

    let list = col()
        .key("timeline-messages/list")
        .w_full()
        .growth(GrowthSpec::default())
        .selection_group(true)
        .virtual_rows(
            s.model.messages.len(),
            ROW_ESTIMATE,
            |s: &AppState, i| std::borrow::Cow::Borrowed(s.model.messages[i].id.as_str()),
            move |s: &AppState, i| rows::message_row(s, i, bubble_max, lane_w),
        );

    Some(
        col()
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
            ),
    )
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
