//! One timeline row: the user's bubble on the right, the assistant's reply on the left.
//! Upstream: `TimelineUserMessageRow.tsx` and `TimelineAssistantRows.tsx` at `UPSTREAM`; the
//! row's outer padding comes from `TimelineRowContent` in `MessagesTimeline.tsx`.

use rune::{Color, El, TextStyle, col, row, text};
use t3_kernel::{AppState, MessageRole};
use t3_ui::{Palette, palette, type_scale};

use crate::LANE_MAX;

/// Upstream `.chat-markdown` is `text-sm leading-relaxed`: 14 pt on a 1.625 line height.
fn body_style() -> TextStyle {
    type_scale::SM.lh(type_scale::SM.size * 1.625)
}

/// Upstream `.chat-markdown p` margin: `0.65rem` between paragraphs.
const PARAGRAPH_GAP: f32 = 10.4;

/// `pb-4` under a user message.
const USER_ROW_PB: f32 = 16.0;
/// `pb-4` under an assistant message: a finished reply carries its meta line.
const ASSISTANT_ROW_PB: f32 = 16.0;
/// The action rows are `opacity-0` at rest but still in flow: an `xs` button is `h-6` (24 pt).
const ACTIONS_LINE_H: f32 = 24.0;
/// `mt-1.5` above the assistant meta line.
const ASSISTANT_META_GAP: f32 = 6.0;

pub(crate) fn message_row(s: &AppState, i: usize, bubble_max: f32) -> El {
    let p = palette(s.dark);
    let message = &s.model.messages[i];
    let (content, pb) = match message.role {
        MessageRole::User => (
            user_message(&p, &message.text, bubble_max, s.dark),
            USER_ROW_PB,
        ),
        MessageRole::Assistant => (assistant_message(&p, &message.text), ASSISTANT_ROW_PB),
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
fn user_message(p: &Palette, body: &str, bubble_max: f32, dark: bool) -> El {
    col()
        .w_full()
        .items_end()
        .gap(4.0)
        .child(
            // `min-w-0 max-w-[80%] rounded-2xl bg-message p-3`
            col()
                .max_w(bubble_max)
                .min_w(0.0)
                .radius(16.0)
                .fill(message_surface(p, dark))
                .padding(12.0)
                .child(body_column(body, p.fg)),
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
fn assistant_message(p: &Palette, body: &str) -> El {
    let body = if body.trim().is_empty() {
        // Upstream shows `(empty response)` for a finished reply with no text.
        "(empty response)"
    } else {
        body
    };
    col()
        .w_full()
        .px(4.0)
        .py(2.0)
        .child(body_column(
            body,
            // Upstream `text-foreground/[calc(90%+contrast-boost/10)]`, with no boost.
            p.fg.alpha(0.9),
        ))
        .child(
            // `AssistantMessageMeta`: `mt-1.5`, then the copy/reply buttons and timestamp, which
            // stay invisible at rest but hold their line open. Their text needs `updatedAt`,
            // which `Message` does not carry yet.
            row().w_full().mt(ASSISTANT_META_GAP).h(ACTIONS_LINE_H),
        )
}

/// Plain text, paragraph by paragraph: a blank line starts a new paragraph and single newlines
/// stay line breaks inside one, as upstream's `lineBreaks` Markdown does.
fn body_column(body: &str, color: Color) -> El {
    let mut out = col().w_full().gap(PARAGRAPH_GAP);
    for paragraph in body_paragraphs(body) {
        out = out.child(
            text(paragraph)
                .font(body_style())
                .color(color)
                .wrap_anywhere()
                .selectable(true),
        );
    }
    out
}

/// Lines of `body` grouped by blank lines; an empty result means there is nothing to draw.
fn body_paragraphs(body: &str) -> Vec<String> {
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    for line in body.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                paragraphs.push(std::mem::take(&mut current));
            }
        } else {
            if !current.is_empty() {
                current.push('\n');
            }
            current.push_str(line);
        }
    }
    if !current.is_empty() {
        paragraphs.push(current);
    }
    paragraphs
}

/// Upstream `--message-surface`: light `color-mix(in srgb, zinc-200 55%, zinc-100)`, dark
/// `color-mix(in srgb, neutral-950 92%, white)`. `t3_ui::Palette` has no message surface, so
/// the step is derived from two palette colours; `Color::mix` blends in linear light, hence
/// the small weights.
fn message_surface(p: &Palette, dark: bool) -> Color {
    p.bg.mix(p.fg, if dark { 0.014 } else { 0.148 })
}

#[cfg(test)]
mod tests {
    use super::body_paragraphs;

    #[test]
    fn blank_lines_split_paragraphs_and_single_breaks_stay_inside() {
        assert_eq!(
            body_paragraphs("one\ntwo\n\nthree"),
            vec!["one\ntwo".to_owned(), "three".to_owned()]
        );
        assert_eq!(
            body_paragraphs("\n\none\n \n  \n"),
            vec!["one".to_owned()]
        );
        assert!(body_paragraphs(" \n\n\t\n").is_empty());
    }
}
