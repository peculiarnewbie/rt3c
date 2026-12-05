//! The panel layout controls at the header's right: thread details, the terminal drawer and the
//! right panel (`PanelLayoutControls.tsx` at `UPSTREAM`).
//!
//! Upstream draws them in `WorkspaceTitlebarControls`, fixed at the window's top right, which the
//! header's `pr-24` leaves room for. While the right panel is open the window-level controls move
//! over the panel and the header keeps only the thread details toggle
//! (`ThreadPanelHeaderControl`, 12 pt from the chat pane's right); rt3c's diff panel draws its own
//! header there, so those two toggles are not drawn while it is open.
//!
//! rt3c has no terminal drawer: its toggle shows, never pressed, and does nothing.

use rune::{Cx, El, Icon, icon, row};
use t3_kernel::canvas::CANVAS_KEY;
use t3_kernel::{AppState, Intent, ThreadId};
use t3_ui::{Palette, icons, palette};

/// `Toggle size="sm"`: 28 pt square.
const TOGGLE: f32 = 28.0;

/// The controls, pinned to the header's right edge: 12 pt (`--workspace-controls-right`) plus
/// `mr-px` from the window, or the header toggle's 12 pt inset while the right panel is open.
pub fn view(s: &AppState, cx: &mut Cx<AppState>, thread: &ThreadId) -> El {
    let p = palette(s.dark);
    // `threadPanelPresentation` follows the canvas: inline when the card fits beside the chat.
    let size = cx.layout_size(CANVAS_KEY).unwrap_or([0.0, 0.0]);
    let presentation = s.chat_canvas(size).presentation;
    let open = s.thread_panel(thread).open(presentation);
    let thread_id = thread.clone();
    let mut controls = row()
        .key("chat-header/panel-controls")
        .h(TOGGLE)
        .gap(4.0)
        .center_y()
        .child(
            toggle(&p, "thread-panel", &icons::SQUARE_MENU, "Toggle thread details panel", open)
                .help("Toggle thread details")
                .on_press(move |s: &mut AppState| {
                    s.send(Intent::ToggleThreadPanel {
                        thread: thread_id.clone(),
                        presentation,
                    })
                }),
        );
    if !s.right_panel_open {
        controls = controls
            .child(
                // TODO(intents): rt3c has no terminal drawer (`terminal.toggle`); inert.
                toggle(&p, "terminal", &icons::PANEL_BOTTOM, "Toggle terminal drawer", false)
                    .help("Toggle terminal drawer"),
            )
            .child(
                toggle(&p, "right-panel", &icons::PANEL_RIGHT, "Toggle right panel", false)
                    .help("Toggle right panel")
                    .on_press(|s: &mut AppState| s.send(Intent::ToggleRightPanel)),
            );
    }
    let right = if s.right_panel_open { 12.0 } else { 13.0 };
    controls.pin(None, Some(12.0), Some(right), None)
}

/// A ghost `Toggle`: `hover:bg-accent`, pressed `bg-(--contrast-accent)`, its icon at 80%.
fn toggle(p: &Palette, id: &str, mark: &'static Icon, label: &str, pressed: bool) -> El {
    // TODO(t3-ui): `--contrast-accent` for the pressed fill; `accent` matches it in both themes'
    // captures.
    let mut t = row()
        .key(format!("chat-header/{id}-toggle"))
        .role("button")
        .label(label.to_owned())
        .checked(pressed)
        .focusable(true)
        .size(TOGGLE, TOGGLE)
        .center()
        .radius(8.0)
        .hover_fill(p.accent)
        .focus_ring(2.0, -2.0, p.ring)
        .child(
            icon(mark, 16.0)
                .key(format!("chat-header/{id}-icon"))
                // `[&_svg]:opacity-80` over `text-foreground`.
                .color(p.fg.alpha(0.8)),
        );
    if pressed {
        t = t.fill(p.accent);
    }
    t
}
