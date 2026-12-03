//! The composer's primary action. Upstream `apps/web/src/components/chat/ComposerPrimaryActions.tsx`
//! at `UPSTREAM`.
//!
//! Default state: a run that can be interrupted and an empty draft show the round Stop button
//! (`bg-destructive/90`, a 12 pt rounded square); otherwise Send is a 32 pt circle
//! (`bg-message-action`) whose arrow-up is disabled while the draft has no sendable content, and
//! becomes the steer arrow (`CornerUpRightIcon`) when a run continues and the user has typed.
//! Upstream's click-to-stop pending phase (`Stopping`, a 10 s timeout, a landed-click guard) waits
//! on a server acknowledgement this client cannot receive yet; Stop here always sends `StopTurn`.

use rune::{Color, El, Icon, Shadow, icon};
use t3_kernel::{AppState, Intent, Thread};
use t3_ui::Palette;
use t3_ui::palette::over;

const BUTTON: f32 = 32.0;

pub(super) fn primary(
    thread: &Thread,
    has_content: bool,
    running: bool,
    p: &Palette,
    surface: Color,
) -> El {
    if running && !has_content {
        stop(thread, p, surface)
    } else {
        send(thread, has_content, running, p, surface)
    }
}

/// `StopGenerationButton`: `size-8 rounded-full bg-destructive/90 text-white shadow-xs
/// shadow-destructive/24 inset-shadow-control-highlight`.
fn stop(thread: &Thread, p: &Palette, surface: Color) -> El {
    let id = thread.id.clone();
    let fill = over(surface, p.destructive, 0.9);
    rune::el()
        .key("composer/stop")
        .role("button")
        .label("Stop generation")
        .help("Interrupt")
        .focusable(true)
        .size(BUTTON, BUTTON)
        .shrink()
        .center()
        .radius(BUTTON / 2.0)
        .fill(fill)
        .shadow(1.0, 2.0, over(p.bg, p.destructive, 0.24))
        .box_shadow(Shadow {
            y: 1.0,
            // `inset-shadow-control-highlight`: white at 16%.
            // TODO(t3-ui): a `--control-highlight` palette token.
            color: over(fill, p.primary_fg, 0.16),
            inset: true,
            ..Shadow::default()
        })
        .hover_fill(p.destructive)
        .on_press(move |s: &mut AppState| s.send(Intent::StopTurn(id.clone())))
        .child(
            icon(&SQUARE, 12.0)
                .key("composer/stop-icon")
                // `text-white`; the palette's white is `primary-foreground`.
                .color(p.primary_fg),
        )
}

/// The round submit button: `h-9 w-9 sm:h-8 sm:w-8 rounded-full`, `bg-message-action` (the
/// palette's `primary`), disabled as `bg-foreground/12 text-muted-foreground`.
fn send(thread: &Thread, has_content: bool, running: bool, p: &Palette, surface: Color) -> El {
    let id = thread.id.clone();
    let steer = running && has_content;
    let label = if steer {
        "Steer message"
    } else {
        "Submit message"
    };
    let mut button = rune::el()
        .key("composer/send")
        .role("button")
        .label(label)
        .help(label)
        .size(BUTTON, BUTTON)
        .shrink()
        .center()
        .radius(BUTTON / 2.0);
    let (fill, ink) = if has_content {
        (p.primary, p.primary_fg)
    } else {
        (over(surface, p.fg, 0.12), p.muted_fg)
    };
    button = button.fill(fill).child(
        icon(mark(steer), if steer { 16.0 } else { 14.0 })
            .key("composer/send-icon")
            .color(ink),
    );
    if has_content {
        button = button
            .focusable(true)
            .shadow(1.0, 2.0, over(p.bg, p.primary, 0.24))
            .box_shadow(Shadow {
                y: 1.0,
                // `inset-shadow-control-highlight`: white at 16%.
                // TODO(t3-ui): a `--control-highlight` palette token.
                color: over(fill, p.primary_fg, 0.16),
                inset: true,
                ..Shadow::default()
            })
            // `hover:bg-message-action-hover`: primary mixed with 10% background.
            // TODO(t3-ui): a `--message-action-hover` palette token; the closest is `primary`.
            .hover_fill(p.primary)
            .on_press(move |s: &mut AppState| crate::submit(s, &id));
    } else {
        button = button.focusable(false).disabled(true);
    }
    button
}

fn mark(steer: bool) -> &'static Icon {
    if steer { &CORNER_UP_RIGHT } else { &ARROW_UP }
}

/// The inline arrow-up SVG in `ComposerPrimaryActions`: 14 × 14, `stroke-width` 1.8.
static ARROW_UP: Icon = Icon {
    name: "composer-arrow-up",
    view: 14.0,
    body: r#"<path d="M7 11.5V2.5M7 2.5L3 6.5M7 2.5L11 6.5" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The 12 pt rounded square in `StopGenerationButton` (`<rect x=2 y=2 width=8 height=8 rx=1.5>`).
static SQUARE: Icon = Icon {
    name: "composer-stop-square",
    view: 12.0,
    body: r#"<rect x="2" y="2" width="8" height="8" rx="1.5" fill="currentColor"/>"#,
};

/// Lucide `corner-up-right`, the send icon while a run continues (`isRunning && !isQueuing`).
static CORNER_UP_RIGHT: Icon = Icon {
    name: "composer-corner-up-right",
    view: 24.0,
    body: r#"<path d="m15 14 5-5-5-5" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M4 20v-7a4 4 0 0 1 4-4h12" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
