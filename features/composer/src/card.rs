//! The composer card: upstream `ComposerSurface.tsx` (`Shell`/`Host`/`Main`) and the default
//! state of `ChatComposer.tsx`'s body and footer at `UPSTREAM`.
//!
//! The card is `--card` at `--glass-opacity` over the page, with a 1 px outline
//! (`--chat-composer-outline`), a 16 pt radius, `shadow-composer` in light and an inset top
//! highlight in dark. Its body has `px-4 pb-2 pt-3.5 sm:pt-4`; the footer has `px-2 pb-2`. The
//! field is upstream's unstyled Tiptap editor: `text-sm` at `leading-relaxed`,
//! `min-h-[calc(2lh+--spacing(2))]`, `max-h-52`, scrolling inside.

use rune::{El, ScrollSpec, Shadow, TextEdit, TextStyle, col, row, text_input};
use t3_kernel::{AppState, Thread};
use t3_ui::palette::over;
use t3_ui::{Palette, type_scale};

use crate::actions;

/// `--chat-content-max-width: 46rem`.
const MAX_WIDTH: f32 = 736.0;
/// `leading-relaxed` (1.625) at `--font-size-prompt` (`--text-sm`, 14 px).
const LINE: f32 = 22.75;
const PROMPT_TEXT: TextStyle = type_scale::SM.lh(LINE);
/// The editor's `p-1` top and bottom around its text.
const FIELD_PAD: f32 = 4.0;
/// `min-h-[calc(2lh+--spacing(2))]`: two lines plus the editor's padding.
const FIELD_MIN_H: f32 = 2.0 * LINE + 2.0 * FIELD_PAD;
/// `max-h-52` (208): the editor scrolls past this.
const FIELD_MAX_H: f32 = 208.0;
/// `DEFAULT_COMPOSER_PLACEHOLDER` (`apps/web/src/composerPlaceholder.ts`).
const PLACEHOLDER: &str = "Ask anything. @ files, $ skills, / commands";

pub(super) fn view(
    s: &AppState,
    thread: &Thread,
    edit: &TextEdit,
    has_content: bool,
    running: bool,
    p: &Palette,
) -> El {
    let surface = crate::surface(p);
    let dark = s.dark;
    // Light: `rgb(0 0 0 / 8%)`; dark: white at 5% (`--chat-composer-outline`). The palette has no
    // outline token; the closest are the foreground at that alpha in light and `primary-foreground`
    // (the palette's white) in dark.
    // TODO(t3-ui): a `--chat-composer-outline` palette token.
    let outline = if dark {
        over(surface, p.primary_fg, 0.05)
    } else {
        over(surface, p.fg, 0.08)
    };

    let mut card = col()
        .key("composer")
        .w_full()
        .min_w(0.0)
        .max_w(MAX_WIDTH)
        // `Main`'s `p-px`: the hairline sits inside the card's own radius, over the fill.
        .padding(1.0)
        .radius(16.0)
        .fill(surface)
        .border(1.0, outline)
        .child(body(thread, edit, p))
        .child(footer(s, thread, has_content, running, p));
    if dark {
        // `dark:shadow-none`, and the after layer's `inset-shadow-2xs` in
        // `--chat-composer-highlight` (white at 3%).
        // TODO(t3-ui): a `--chat-composer-highlight` palette token.
        card = card.box_shadow(Shadow {
            y: 1.0,
            color: over(surface, p.primary_fg, 0.03),
            inset: true,
            ..Shadow::default()
        });
    } else {
        // `shadow-composer`: `0 1px 2px rgb(0 0 0 / 5%)`.
        // TODO(t3-ui): a `--shadow-composer` palette token.
        card = card.shadow(1.0, 2.0, over(p.bg, p.fg, 0.05));
    }
    card
}

/// `data-chat-composer-body="true"`: `relative px-4 pb-2 pt-3.5 sm:pt-4`, holding the prompt
/// field. Attachments, queued edits, the command menu and the speech preview are other states.
fn body(thread: &Thread, edit: &TextEdit, p: &Palette) -> El {
    let edit_thread = thread.id.clone();
    let submit_thread = thread.id.clone();
    let field = text_input(edit, PROMPT_TEXT)
        .key("composer/input")
        .w_full()
        .min_w(0.0)
        .wrap_anywhere()
        // Upstream labels it "Message <thread title>".
        .label(format!("Message {}", thread.title))
        .placeholder(PLACEHOLDER, p.muted_fg)
        .caret_color(p.fg)
        .color(p.fg)
        .reveal_caret_on_focus(true)
        .on_edit(move |s: &mut AppState| {
            s.slots
                .get_mut::<crate::ComposerState>()
                .drafts
                .entry(edit_thread.clone())
                .or_default()
        })
        .on_submit(move |s: &mut AppState, _tx: &mut rune::Tx| crate::submit(s, &submit_thread));
    // The editor is `-m-1 p-1` inside the body's `px-4 pt-4 pb-2`: its box reaches 4 pt into
    // the body padding, and its own 4 pt padding puts the text back where the body's padding
    // would. Build the same box with 12/4 instead of negative margins. It grows line by line,
    // then scrolls at `max-h-52`.
    col()
        .key("composer/body")
        .w_full()
        .min_w(0.0)
        .px(12.0)
        .pt(12.0)
        .pb(4.0)
        .child(
            col()
                .key("composer/field")
                .w_full()
                .min_w(0.0)
                .shrink()
                .padding(FIELD_PAD)
                .min_h(FIELD_MIN_H)
                .max_h(FIELD_MAX_H)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(field.animate_edit_layout()),
        )
}

/// `data-chat-composer-footer="true"`: `flex items-center px-2 pb-2`. Upstream starts the row with
/// the attach button (`me-2`), ends it with the controls and the primary action: the model picker,
/// the idle dictation button and Send/Stop are built; effort and permissions controls are other
/// cards.
fn footer(s: &AppState, thread: &Thread, has_content: bool, running: bool, p: &Palette) -> El {
    let surface = crate::surface(p);
    row()
        .key("composer/footer")
        .w_full()
        .min_w(0.0)
        .px(8.0)
        .pb(8.0)
        .gap(8.0)
        .center_y()
        .child(crate::footer::attach(p, surface))
        .child(
            row()
                .key("composer/footer-controls")
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .justify_end()
                .child(crate::model_picker::trigger(s, &thread.id)),
        )
        .child(crate::footer::speech(p, surface))
        .child(actions::primary(thread, has_content, running, p, surface))
}
