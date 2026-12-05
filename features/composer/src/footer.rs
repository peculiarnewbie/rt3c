//! The composer footer's attach and dictation buttons. Upstream (at `UPSTREAM`):
//! `apps/web/src/components/chat/ComposerAttachmentStrip.tsx` (`ComposerAttachButton`) and
//! `apps/web/src/components/chat/ComposerSpeechButton.tsx` (`ComposerSpeechButton`), placed by
//! `ChatComposer.tsx`'s footer (`data-chat-composer-footer`) and
//! `ComposerPrimaryActions.tsx`'s `children` slot.
//!
//! Both are upstream's ghost `icon-sm` buttons: a 28 pt square (`size-8 sm:size-7`),
//! `rounded-[--control-radius]` (8 pt), `hover:bg-accent`, with the icon in
//! `--contrast-muted-foreground` (the palette's `muted_fg`) at 16 pt (`size-4`). The paperclip
//! sits at the footer's left edge, `me-2` from the rest of the row, painted 1 pt low
//! (`translate-y-px`); the mic sits immediately before Send/Stop, 8 pt away (`gap-2`). Neither
//! takes focus from the editor (`onPointerDown` prevents the default), so both keep the
//! composer focused while they are pressed.
//!
//! Upstream's attach button only appears when the server accepts uploads
//! (`showComposerAttachAction`, `fileStagingLimit !== null`) and its mic only while dictation is
//! available and idle (`speechInput.available`, `state.phase === "idle"`). `t3_kernel` carries
//! neither capability yet, so this draws the default experience: both visible on a thread's
//! composer. The recording pill upstream swaps in for the mic needs a voice state this client
//! does not have.
//!
//! Neither button can do its job yet: rt3c has no file-picker or microphone intent, so a press
//! draws its hover/press feedback and changes nothing. Opening the file dialog and starting
//! dictation are listed under "still differs" on the card, not blocked on a kernel field yet.

use rune::{Color, El, Icon, el, icon};
use t3_kernel::AppState;
use t3_ui::palette::over;
use t3_ui::{Palette, icons};

/// `--control-radius: 0.5rem`.
const CONTROL_RADIUS: f32 = 8.0;
/// `Button size="icon-sm"`: `size-8 sm:size-7`.
const BUTTON: f32 = 28.0;
/// `[&_svg:not([class*='size-'])]:size-4` on a desktop-width window.
const ICON: f32 = 16.0;

/// `ComposerAttachButton`: the ghost button variant with the paperclip at the footer's start.
pub(super) fn attach(p: &Palette, surface: Color) -> El {
    ghost(p, surface, "composer/attach", "Attach files").child(
        icon(&PAPERCLIP, ICON)
            .key("composer/attach-icon")
            .color(p.muted_fg)
            // `translate-y-px`: the clip's weight sits in its upper loop.
            .offset(0.0, 1.0),
    )
}

/// `ComposerSpeechButton` in its idle phase: the ghost mic button left of the primary action.
pub(super) fn speech(p: &Palette, surface: Color) -> El {
    ghost(p, surface, "composer/speech", "Start voice input").child(
        icon(&icons::MIC, ICON)
            .key("composer/speech-icon")
            .color(p.muted_fg),
    )
}

/// `Button variant="ghost" size="icon-sm"`: transparent, an 8 pt-radius hover fill, the icon
/// color from `--control-icon-color` (`--contrast-muted-foreground`). The press scale is the
/// button primitive's `active:scale-[0.97]`; `preserve_focus_on_press` is `onPointerDown`'s
/// `preventDefault`, which keeps the editor focused.
fn ghost(p: &Palette, surface: Color, key: &str, label: &str) -> El {
    el().key(key)
        .role("button")
        .label(label)
        // `SharedTooltipTrigger`: the label, above the button (`TooltipPopup`'s default side).
        .help(label)
        .help_above()
        .focusable(true)
        .preserve_focus_on_press(true)
        .size(BUTTON, BUTTON)
        .shrink()
        .center()
        .radius(CONTROL_RADIUS)
        .fill(Color::TRANSPARENT)
        // `hover:bg-accent`, flattened onto the composer's glass as the footer's model trigger
        // does.
        .hover_fill(over(surface, p.fg, 0.04))
        .press_scale(0.97)
        // No file picker or microphone intent exists yet; the press still shows its feedback.
        .on_press(|_: &mut AppState| {})
}

/// Lucide `paperclip`, the mark in `ComposerAttachButton`.
static PAPERCLIP: Icon = Icon {
    name: "composer-paperclip",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m16 6-8.414 8.586a2 2 0 0 0 2.829 2.829l8.414-8.586a4 4 0 1 0-5.657-5.657l-8.379 8.551a6 6 0 1 0 8.485 8.485l8.379-8.551"/></g>"#,
};

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};
    use t3_kernel::{Route, ThreadId, fixture};

    fn composer() -> AppState {
        AppState {
            model: fixture::sample_model(),
            route: Route::Thread(ThreadId("t-3".into())),
            dark: true,
            ..AppState::default()
        }
    }

    fn test_view(s: &AppState, cx: &mut rune::Cx<AppState>) -> rune::El {
        crate::view(s, cx).unwrap_or_else(|| rune::col().key("test-root").w_full().h_full())
    }

    /// Both controls sit in the footer row: the attach at its left edge, the mic directly
    /// before the primary action (upstream's `me-2` and the primary actions' `gap-2`).
    #[test]
    fn attach_leads_the_footer_and_the_mic_precedes_send() {
        let mut rt = Runtime::new(composer(), test_view, (1280.0, 800.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        let (attach, _) = rt.presented("composer/attach").expect("the attach button");
        let (controls, _) = rt
            .presented("composer/footer-controls")
            .expect("the footer controls");
        let (speech, _) = rt.presented("composer/speech").expect("the mic button");
        let (send, _) = rt.presented("composer/send").expect("the send button");
        assert!(attach[0] < controls[0], "attach leads the row");
        assert!(speech[0] + speech[2] <= send[0], "mic sits before send");
        assert!((send[0] - (speech[0] + speech[2])).abs() < 9.0, "gap-2");
    }

    /// Upstream's pointer handlers never blur the editor, and a press asks for nothing yet.
    #[test]
    fn pressing_either_button_keeps_the_editor_focused_and_changes_nothing() {
        let mut rt = Runtime::new(composer(), test_view, (1280.0, 800.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        let (field, _) = rt.presented("composer/input").expect("the prompt field");
        let (fx, fy) = (field[0] + field[2] / 2.0, field[1] + field[3] / 2.0);
        rt.pointer_move(fx, fy);
        rt.pointer_down(fx, fy);
        rt.pointer_up(fx, fy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.presented_focus_key(), Some("composer/input"));

        let before = rt.state.intents.len();
        for key in ["composer/attach", "composer/speech"] {
            let (rect, _) = rt.presented(key).expect(key);
            let (x, y) = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0);
            assert_eq!(
                rt.presented_focus_key(),
                Some("composer/input"),
                "{key} keeps the editor focused"
            );
        }
        assert_eq!(rt.state.intents.len(), before);
    }
}
