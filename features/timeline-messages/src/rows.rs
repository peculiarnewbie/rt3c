//! One timeline row: the user's bubble on the right, the assistant's reply on the left, or the
//! work between them ([`crate::work`]). Upstream: `TimelineUserMessageRow.tsx`,
//! `TimelineAssistantRows.tsx` and the `work`/`work-live`/`work-toggle` rows of
//! `MessagesTimeline.tsx` at `UPSTREAM`; the row's outer padding comes from `TimelineRowContent`
//! in `MessagesTimeline.tsx`. Both message bodies render through `ChatMarkdown` upstream, so both
//! do here (see [`crate::markdown`]).

use rune::{El, col, row};
use t3_kernel::{AppState, Message, MessageRole, TimelineItem};
use t3_ui::{Palette, palette};

use crate::LANE_MAX;
use crate::approval;
use crate::markdown;
use crate::work;

/// `pb-4` under a user message.
const USER_ROW_PB: f32 = 16.0;
/// `pb-4` under an assistant message: a finished reply carries its meta line.
const ASSISTANT_ROW_PB: f32 = 16.0;
/// The action rows are `opacity-0` at rest but still in flow: an `xs` button is `h-6` (24 pt).
const ACTIONS_LINE_H: f32 = 24.0;
/// `mt-1.5` above the assistant meta line.
const ASSISTANT_META_GAP: f32 = 6.0;
/// `px-1` around an assistant reply.
const ASSISTANT_INSET: f32 = 4.0;
/// `p-3` inside the user bubble.
const BUBBLE_PAD: f32 = 12.0;

pub(crate) fn timeline_row(s: &AppState, item: &TimelineItem, bubble_max: f32, lane_w: f32) -> El {
    match item {
        TimelineItem::Message(i) => message_row(s, *i, bubble_max, lane_w),
        TimelineItem::Work(group) => work::group_row(s, group, lane_w),
        TimelineItem::Approval(index) => {
            approval::approval_row(s, &s.model.approvals[*index], lane_w)
        }
    }
}

pub(crate) fn message_row(s: &AppState, i: usize, bubble_max: f32, lane_w: f32) -> El {
    let p = palette(s.dark);
    let message = &s.model.messages[i];
    let (content, pb) = match message.role {
        MessageRole::User => (user_message(s, &p, message, bubble_max), USER_ROW_PB),
        MessageRole::Assistant => (
            assistant_message(s, &p, message, lane_w - ASSISTANT_INSET * 2.0),
            ASSISTANT_ROW_PB,
        ),
    };
    // Upstream's `MessageAuthorHeading` is an `sr-only` h3; a labelled group names the author
    // for assistive tech without drawing anything.
    let author = match message.role {
        MessageRole::User => "You",
        MessageRole::Assistant => "T3 Code",
    };
    // `messages-timeline-row-frame` > `chat-content-lane`: a centred lane capped at 46rem.
    col()
        .w_full()
        .items_center()
        .role("group")
        .label(author)
        .child(col().w_full().max_w(LANE_MAX).pb(pb).child(content))
}

/// `group flex flex-col items-end gap-1`: the bubble above, its actions line below.
fn user_message(s: &AppState, p: &Palette, message: &Message, bubble_max: f32) -> El {
    // `min-w-0 max-w-[80%] rounded-2xl bg-message p-3`
    col()
        .w_full()
        .items_end()
        .gap(4.0)
        .child(
            col()
                .max_w(bubble_max)
                .min_w(0.0)
                .radius(16.0)
                .fill(p.message)
                .padding(BUBBLE_PAD)
                .child(markdown::body(
                    s,
                    p,
                    &message.id,
                    &message.text,
                    (bubble_max - BUBBLE_PAD * 2.0).max(0.0),
                    true,
                )),
        )
        .child(
            // `flex w-full max-w-[80%] justify-end pe-1`: the timestamp and copy buttons are
            // invisible until hover but take this line's height, so it stays reserved until the
            // model carries `createdAt` and message actions exist.
            row()
                .w_full()
                .max_w(bubble_max)
                .justify_end()
                .pr(4.0)
                .h(ACTIONS_LINE_H),
        )
}

/// `relative min-w-0 px-1 py-0.5` around the reply body.
fn assistant_message(s: &AppState, p: &Palette, message: &Message, width: f32) -> El {
    // Upstream shows `(empty response)` for a finished reply with no text, inside ChatMarkdown.
    let body = if message.text.trim().is_empty() {
        "(empty response)"
    } else {
        message.text.as_str()
    };
    col()
        .w_full()
        .px(ASSISTANT_INSET)
        .py(2.0)
        .child(markdown::body(
            s,
            p,
            &message.id,
            body,
            width.max(0.0),
            false,
        ))
        .child(
            // `AssistantMessageMeta`: `mt-1.5`, then the copy/reply buttons and timestamp, which
            // stay invisible at rest but hold their line open. Their text needs `updatedAt`,
            // which `Message` does not carry yet.
            row().w_full().mt(ASSISTANT_META_GAP).h(ACTIONS_LINE_H),
        )
}
