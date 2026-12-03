//! The conversation timeline. Upstream: `apps/web/src/components/chat/MessagesTimeline.tsx`,
//! `TimelineUserMessageRow.tsx`, `TimelineAssistantRows.tsx` and `TimelineRowParts.tsx` at
//! `UPSTREAM`. This card draws plain-text messages only: Markdown, attachments, timestamps,
//! message actions, run states and folds land with their own cards.

mod rows;

use rune::{Cx, El, GrowthSpec, ScrollSpec, col, el, text};
use t3_kernel::{AppState, Feature, Message, MessageRole, Region, View};
use t3_ui::{Palette, palette, type_scale};

pub const FEATURES: &[Feature] = &[Feature {
    id: "timeline-messages",
    region: Region::Timeline,
    order: 0,
    view,
}];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("timeline-messages-default", |_| {}),
    ("timeline-messages-empty", empty),
    ("timeline-messages-long-text", long_text),
    ("timeline-messages-many", many),
];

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
            move |s: &AppState, i| rows::message_row(s, i, bubble_max),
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

fn empty(s: &mut AppState) {
    s.model.messages.clear();
}

fn long_text(s: &mut AppState) {
    s.model.messages = vec![
        Message {
            id: "long-user".into(),
            role: MessageRole::User,
            text: "The last release notes were hard to scan: every fix sits in one long paragraph, \
                   so the upgrade checklist and the breaking changes blur together. Could you \
                   rewrite them as a short summary first, then a section per change with the \
                   migration step beside it? Keep the version numbers and the links, and leave \
                   out the internal ticket ids this time.\n\nA second paragraph so the bubble has \
                   to wrap and grow rather than stay on one line."
                .into(),
        },
        Message {
            id: "long-assistant".into(),
            role: MessageRole::Assistant,
            text: "Here is a tighter structure for the release notes.\n\nSummary: two sentences on \
                   what changed for people upgrading from the previous version, naming the one \
                   change that needs action.\n\nBreaking changes: one heading per change, the new \
                   call beside the old one, and the migration step in a sentence. Everything that \
                   only renames or moves stays in a short paragraph underneath.\n\nFixes and \
                   additions follow in separate lists, ordered by what a reader is most likely to \
                   hit, with links to the pull requests and no internal ticket ids."
                .into(),
        },
    ];
}

fn many(s: &mut AppState) {
    let mut messages = Vec::with_capacity(80);
    for i in 0..70 {
        // One reply per question, so every assistant message is the terminal reply of its run,
        // as the meta line below it is drawn for.
        let user = i % 2 == 0;
        let text = if user {
            format!(
                "Question {}: can you check the {} path and tell me what changed?",
                i / 2 + 1,
                ["login", "upload", "settings", "billing"][i % 4]
            )
        } else {
            format!(
                "Reply {i}: the {} path is fine now. I moved the guard before the first await, \
                 added a regression test, and ran the suite twice without a failure.",
                ["login", "upload", "settings", "billing"][i % 4]
            )
        };
        messages.push(Message {
            id: format!("many-{i}"),
            role: if user {
                MessageRole::User
            } else {
                MessageRole::Assistant
            },
            text,
        });
    }
    s.model.messages = messages;
}
