//! A message body as Markdown. Upstream: `apps/web/src/components/ChatMarkdown.tsx`,
//! `apps/web/src/components/chat/MarkdownCodeBlock.tsx`,
//! `apps/web/src/components/chat/MarkdownTable.tsx` and the `.chat-markdown` rules in
//! `apps/web/src/index.css`, all at `UPSTREAM`.
//!
//! Both roles render through ChatMarkdown upstream: the user's bubble with
//! `user-message-markdown` and hard line breaks, the assistant's reply with the lane's
//! foreground. `rune_kit::Markdown` draws the document; this module maps `.chat-markdown`'s
//! tokens onto a [`MarkdownStyle`] and adds the code block's language header and its wrap/copy
//! actions. Clipboard writes are Rune's (`Tx::copy`), so a feature still does no platform work.

use rune::{Color, El, Icon, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{CodeFrame, Markdown, MarkdownStyle};
use t3_kernel::AppState;
use t3_ui::{Palette, palette::over, type_scale};

use crate::icons;
use crate::MarkdownState;

/// Code cards are `rounded-lg`; `.chat-markdown pre` is `rounded-[0.5rem]` but the frame wins.
const CODE_RADIUS: f32 = 8.0;
/// `.chat-markdown p, ul, ol, blockquote, pre, .chat-markdown-table-container { margin: .65rem 0 }`.
const BLOCK_GAP: f32 = 10.4;
/// `.chat-markdown pre { padding: .8rem .9rem }`.
const CODE_PAD: [f32; 2] = [14.4, 12.8];
/// `MarkdownCodeBlockFrame`: `pt-1.5 pr-1.5 pl-3`, around icons `size-6`.
const CODE_HEADER_TOP: f32 = 6.0;
const CODE_HEADER_LEFT: f32 = 12.0;
const CODE_HEADER_RIGHT: f32 = 6.0;
const CODE_HEADER_H: f32 = 30.0;

/// `text-2xs` (11 / 16); t3-ui has no token below `XS`, so the header uses `XS`'s 12 pt.
/// TODO(t3-ui): --text-2xs (0.6875rem, line-height calc(1 / .6875)).
fn header_font() -> TextStyle {
    type_scale::XS.lh(16.0)
}

/// `--font-size-code` (13 / 17.875: the frame is `leading-snug`).
/// TODO(t3-ui): --font-size-code (13px, `leading-snug`).
fn code_font() -> TextStyle {
    TextStyle::new(13.0, 400.0).mono().lh(17.9)
}

/// `.chat-markdown` headings: `margin: 1.25rem 0 .5rem`, weight 600, line-height 1.3.
/// TODO(t3-ui): --text-xl (1.25rem) and --text-lg (1.125rem); t3-ui's scale stops at 16 pt.
fn heading(size: f32, line_height: f32) -> TextStyle {
    TextStyle::new(size, 600.0).lh(line_height)
}

/// The surface a code card sits on: `bg-secondary` in light, `dark:bg-input/32` with no border
/// in dark. `input/32` is white at 11% times 32% composited over the message's own surface, so a
/// code block in a user bubble is lighter than the bubble, as the browser paints it.
fn code_surface(p: &Palette, dark: bool, surface: Color) -> (Color, Color) {
    if dark {
        (over(surface, p.primary_fg, 0.11 * 0.32), Color::TRANSPARENT)
    } else {
        (p.secondary, over(p.bg, p.border, 0.7))
    }
}

/// One message's Markdown body, `width` points wide inside its row or bubble.
pub(crate) fn body(
    s: &AppState,
    p: &Palette,
    id: &str,
    source: &str,
    width: f32,
    is_user: bool,
) -> El {
    let dark = s.dark;
    let surface = if is_user { p.message } else { p.bg };
    // `text-foreground/[calc(90%+contrast-boost/10)]` at the default boost; the user bubble's
    // `text-message-foreground` is the plain foreground.
    let ink = if is_user { p.fg } else { p.fg.alpha(0.9) };
    let (code_fill, code_border) = code_surface(p, dark, surface);
    let header_ink = over(code_fill, p.fg, 0.72);
    let unwrapped = s
        .slots
        .get::<MarkdownState>()
        .map(|state| state.unwrapped.clone())
        .unwrap_or_default();
    let style = chat_markdown_style(p, dark, surface, ink, width);
    let id = id.to_owned();
    let wrap_key = (id.clone(), unwrapped.clone());
    let frame_id = id.clone();
    let frame_unwrapped = unwrapped.clone();
    let frame_palette = *p;

    Markdown::new(source)
        .selectable(true)
        .wrap_anywhere(true)
        .scroll_wide(true)
        .hard_breaks(is_user)
        // External links open in the system browser as upstream's do. Relative file links need
        // the editor/file-preview intents this card does not have yet.
        .on_link_tx(|_: &mut AppState, url: &str, tx: &mut Tx| {
            let _ = tx.open_url(url);
        })
        .code_wrap(move |index, _| !unwrapped.contains(&code_key(&id, index)))
        .code_wrap_key(wrap_key)
        .code_frame_key((dark, frame_id.clone(), is_user, frame_unwrapped))
        .code_frame(move |card, frame| {
            code_card(
                &frame_palette,
                dark,
                frame_id.clone(),
                code_fill,
                code_border,
                header_ink,
                card,
                frame,
            )
        })
        .render(&style)
        .key("markdown")
}

/// The key a code block's wrap override is filed under: the message and its fence index.
pub(crate) fn code_key(message: &str, index: usize) -> String {
    format!("{message}/{index}")
}

/// `.chat-markdown`'s document style over the palette.
fn chat_markdown_style(
    p: &Palette,
    dark: bool,
    surface: Color,
    ink: Color,
    width: f32,
) -> MarkdownStyle {
    // TODO(t3-ui): --info-foreground (blue-700 light / blue-400 dark); primary is the closest.
    let link = p.primary;
    let table_rule = over(surface, p.border, 0.6);
    // `blockquote { border-inline-start: 2px solid color-mix(in srgb, currentcolor 35%, transparent) }`.
    let quote_rule = over(surface, p.fg, 0.35 * ink.a);
    // `hr` takes `currentcolor` in light and `--contrast-muted-foreground` in dark.
    let rule = if dark { p.muted_fg } else { ink };

    MarkdownStyle::neutral(dark)
        .text(ink)
        // List markers take the item's ink; levels 4+ headings get `heading_color` instead.
        .muted(ink)
        .link(link)
        // `a { text-decoration: none }`: the dotted hover of the web app's `background-image`
        // has no Rune equivalent, so the hover underline stays Rune's.
        .link_underline(Color::TRANSPARENT)
        .link_hover(link)
        .body_font(type_scale::SM.lh(22.75))
        .paragraph_margin(BLOCK_GAP, BLOCK_GAP)
        .heading_margin(1, 20.0, 8.0)
        .heading_margin(2, 20.0, 8.0)
        .heading_margin(3, 20.0, 8.0)
        .heading_margin(4, 20.0, 8.0)
        .heading_font(1, heading(20.0, 26.0))
        .heading_font(2, heading(18.0, 23.4))
        .heading_font(3, heading(16.0, 20.8))
        .heading_font(4, heading(14.0, 18.2))
        // `.chat-markdown h1..h6 { color: var(--contrast-foreground) }`; h6's muted tone is
        // folded into this because Rune has one heading colour for every level.
        .heading_color(p.fg)
        .strong_weight(700.0)
        .inline_code_font(0.85, 400.0)
        .inline_code_pad(4.2)
        .inline_code_bg(over(surface, p.fg, 0.10))
        .inline_code_text(p.fg)
        // `ul` is `disc`, `ul ul` `circle`, `ul ul ul` `square`, 1.25rem in and 0.25rem between
        // items. `.chat-markdown ol ol` and `ol ol ol` can't swap Rune's decimal markers.
        .list(20.0, 4.0)
        .list_markers_outside(true)
        .list_nested_indent(20.0, 20.0)
        .list_margin(BLOCK_GAP, BLOCK_GAP)
        .quote(quote_rule, 2.0, 12.8, ink)
        .quote_margin(BLOCK_GAP, BLOCK_GAP)
        .rule(rule)
        .rule_margin(0.0, 0.0)
        .image_margin(BLOCK_GAP, BLOCK_GAP)
        // Code: the card's fill sits on the wrapping frame (see `code_card`), and the pre keeps
        // `padding: .8rem .9rem` with no chrome of its own.
        .code_block(Color::TRANSPARENT, Color::TRANSPARENT)
        .code_block_padding(CODE_PAD[0], CODE_PAD[1])
        .code_block_radius(0.0)
        .code_block_font(code_font())
        .code_block_text(ink)
        .plain_code_text(ink)
        .code_margin(BLOCK_GAP, BLOCK_GAP)
        .wide_fade(0.0)
        // `.chat-markdown table`: full width, no outline or header fill, a rule under every row
        // (including the last, as `tbody td` has one), 0.45rem 0.75rem cells, header 600 at
        // 0.55rem block padding, first cell flush left.
        .table_outline(None)
        .table_rules(table_rule)
        .table_header_rule(table_rule)
        .table_header_fill(Color::TRANSPARENT)
        .table_header_text(ink)
        .table_header_weight(600.0)
        .table_font(type_scale::SM)
        .table_cell_padding(12.0, 7.2)
        .table_header_pad(12.0, 8.8)
        .table_flush_left(true)
        .table_full_width(true)
        .table_margin(BLOCK_GAP, BLOCK_GAP)
        .table_min_column(0.0)
        .table_scroll_bar(
            over(surface, p.muted_fg, 0.6),
            over(surface, p.muted_fg, 0.8),
        )
        // Task boxes are the browser's checkbox in the web app, at its default size.
        // TODO(t3-ui): the native checkbox's checked blue.
        .task_checkbox(
            13.0,
            3.0,
            0.0,
            None,
            p.primary,
            p.primary_fg,
            Color::TRANSPARENT,
            p.input,
        )
        .text_width(width)
}

/// `MarkdownCodeBlockFrame`: the surface, its language header and the highlighted pre.
fn code_card(
    p: &Palette,
    dark: bool,
    message: String,
    fill: Color,
    border: Color,
    header_ink: Color,
    card: El,
    frame: &CodeFrame<'_>,
) -> El {
    let wrapped = frame.wrapped;
    let language = frame.language.unwrap_or("text").to_owned();
    let wrap_label = if wrapped {
        "Disable line wrap"
    } else {
        "Wrap lines"
    };
    let key = code_key(&message, frame.index);
    let toggle_key = key.clone();
    let toggle_wrapped = wrapped;
    let code = trimmed_code(frame.source);
    let wrap_button = code_button(p, dark, fill, &icons::WRAP_TEXT, wrap_label, wrapped)
        .key("wrap")
        .on_press(move |s: &mut AppState| {
            let unwrapped = &mut s.slots.get_mut::<MarkdownState>().unwrapped;
            match unwrapped.iter().position(|entry| *entry == toggle_key) {
                Some(at) if !toggle_wrapped => {
                    unwrapped.remove(at);
                }
                None if toggle_wrapped => unwrapped.push(toggle_key.clone()),
                _ => {}
            }
        });
    let copy_button = code_button(p, dark, fill, &icons::COPY, "Copy code", false)
        .key("copy")
        .on_press_tx(move |_: &mut AppState, tx: &mut Tx| tx.copy(code.clone()));

    col()
        .key("code-card")
        .w_full()
        .min_w(0.0)
        .radius(CODE_RADIUS)
        .clip_rounded(CODE_RADIUS)
        .fill(fill)
        .border(1.0, border)
        .child(
            row()
                .key("code-header")
                .w_full()
                .h(CODE_HEADER_H)
                .pt(CODE_HEADER_TOP)
                .pl(CODE_HEADER_LEFT)
                .pr(CODE_HEADER_RIGHT)
                .center_y()
                .gap(2.0)
                .child(
                    text(language)
                        .font(header_font())
                        .color(header_ink)
                        .grow(1.0)
                        .truncate(),
                )
                .child(wrap_button)
                .child(copy_button),
        )
        .child(card)
}

/// `.chat-markdown-codeblock` buttons: `ghost-muted` at rest, `secondary` while the wrap is on.
fn code_button(
    p: &Palette,
    dark: bool,
    surface: Color,
    glyph: &'static Icon,
    label: &str,
    active: bool,
) -> El {
    // Both variants are translucent white in the dark theme; flatten them over the code card.
    let (fill, ink) = if active {
        let fill = if dark {
            over(surface, p.primary_fg, 0.03)
        } else {
            p.secondary
        };
        (fill, p.secondary_fg)
    } else {
        (Color::TRANSPARENT, p.muted_fg)
    };
    let hover = if dark {
        over(surface, p.primary_fg, 0.04)
    } else {
        p.accent
    };
    el()
        .role("button")
        .label(label)
        .focusable(true)
        .size(24.0, 24.0)
        .center()
        .radius(8.0)
        .fill(fill)
        .border(1.0, Color::TRANSPARENT)
        .hover(hover)
        .child(icon(glyph, 14.0).color(ink))
}

/// `handleCopy`: a code block copies without the newline the parser keeps.
fn trimmed_code(source: &str) -> String {
    source.strip_suffix('\n').unwrap_or(source).to_owned()
}

#[cfg(test)]
mod tests {
    use super::trimmed_code;

    #[test]
    fn copy_omits_one_trailing_newline() {
        assert_eq!(trimmed_code("fn main() {}\n"), "fn main() {}");
        assert_eq!(trimmed_code("fn main() {}"), "fn main() {}");
        assert_eq!(trimmed_code("a\n\n"), "a\n");
    }
}
