//! The popup box, its backdrop, and the viewport that places it in the window.

use super::options::{DialogOptions, DialogPlacement, DialogVariant};
use super::parts::close_button;
use super::{Kind, RADIUS};
use crate::Palette;
use rune::{El, Shadow, col, el};
use std::rc::Rc;

/// `CommandDialogViewport`'s desktop top gap: `25vh`.
const TOP_OFFSET: f32 = 0.25;
/// `CommandDialogViewport`'s desktop bottom gap: `pb-[10vh]`.
const TOP_BOTTOM_GAP: f32 = 0.10;
/// `max-h-105`: the command dialog's popup cap, which `90vh-26.25rem` reserves room for.
const COMMAND_MAX_HEIGHT: f32 = 420.0;

/// The popup box alone, without the backdrop or modal wiring: `DialogPopup` /
/// `AlertDialogPopup`'s chrome. The close button is drawn but inert; use [`layer`]
/// for a dialog a person can close.
pub fn popup(p: &Palette, options: &DialogOptions, content: El) -> El {
    let close = options
        .show_close_button
        .then(|| close_button(p, format!("{}/close", options.key)));
    surface(p, options, Kind::Dialog, content, close)
}

/// The alert dialog box alone, like [`popup`] but with `role="alertdialog"` and no
/// close button (upstream `AlertDialogPopup` has none).
pub fn alert_popup(p: &Palette, options: &DialogOptions, content: El) -> El {
    surface(p, options, Kind::Alert, content, None)
}

/// The popup plus its backdrop and placing viewport, as one modal. `dismiss` runs on
/// Escape, on a press on the backdrop, and on the close button in the corner.
pub fn layer<S: 'static>(
    p: &Palette,
    options: &DialogOptions,
    dismiss: impl Fn(&mut S) + 'static,
    content: El,
) -> El {
    modal_layer(p, options, Kind::Dialog, Rc::new(dismiss), content)
}

/// [`layer`] with upstream `AlertDialogPopup`: no close button, `role="alertdialog"`,
/// and Escape/backdrop dismissal through `dismiss`.
pub fn alert_layer<S: 'static>(
    p: &Palette,
    options: &DialogOptions,
    dismiss: impl Fn(&mut S) + 'static,
    content: El,
) -> El {
    modal_layer(p, options, Kind::Alert, Rc::new(dismiss), content)
}

fn modal_layer<S: 'static>(
    p: &Palette,
    options: &DialogOptions,
    kind: Kind,
    dismiss: Rc<dyn Fn(&mut S)>,
    content: El,
) -> El {
    let close = (kind == Kind::Dialog && options.show_close_button).then(|| {
        let dismiss = dismiss.clone();
        close_button(p, format!("{}/close", options.key)).on_press(move |s: &mut S| dismiss(s))
    });
    let mut popup = surface(p, options, kind, content, close);
    let modal_dismiss = dismiss.clone();
    popup = popup.modal(true, move |s: &mut S| modal_dismiss(s));
    layer_root(p, options, popup)
}

/// The popup's box. `close` is appended last so it paints above the content and lands
/// after it in Tab order, as upstream's `DialogPrimitive.Close` does.
fn surface(p: &Palette, options: &DialogOptions, kind: Kind, content: El, close: Option<El>) -> El {
    let mut popup = col()
        .key(options.key.clone())
        .role(kind.role())
        .label(options.label.clone())
        .min_w(0.0)
        .min_h(0.0)
        .shrink()
        .transition(rune::Transition::scale(0.98));
    popup = match options.variant {
        DialogVariant::Default => {
            let mut boxed = popup
                .w_full()
                // `dialog-glass border`: an 80% background tinted glass over the blurred
                // window, upstream's flat 1 px border and its shadow (`shadow_dialog` carries
                // the dark variant's black/90%).
                .fill(p.bg.alpha(0.80))
                .backdrop_blur(12.0)
                .border(1.0, p.border)
                .border_layout()
                .radius(RADIUS)
                .clip_rounded(RADIUS)
                .box_shadow(Shadow {
                    y: 24.0,
                    blur: if p.dark { 72.0 } else { 64.0 },
                    spread: if p.dark { -20.0 } else { -24.0 },
                    color: p.shadow_dialog,
                    ..Shadow::default()
                });
            if p.dark {
                boxed = boxed.box_shadow(Shadow {
                    y: 1.0,
                    color: p.dialog_inset,
                    inset: true,
                    ..Shadow::default()
                });
            }
            if let Some(width) = options.max_width {
                boxed = boxed.max_w(width);
            }
            boxed
        }
        DialogVariant::Media => {
            // `max-h-[92vh] w-auto max-w-[92vw] overflow-visible rounded-none border
            // border-transparent bg-transparent p-0 shadow-none`. The window-sized caps
            // belong to layer_root.
            popup.w_fit()
        }
    };
    if let Some(height) = options.max_height {
        popup = popup.max_h(height);
    }
    popup = popup.child(content);
    if let Some(close) = close {
        popup = popup.child(close.pin(None, Some(8.0), Some(8.0), None));
    }
    popup
}

/// Backdrop + placing viewport. The popup is already the modal; this wrapper only
/// positions it in the window and dims what is behind.
fn layer_root(p: &Palette, options: &DialogOptions, popup: El) -> El {
    let media = options.variant == DialogVariant::Media;
    let scrim = el()
        .key(format!("{}/backdrop", options.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(if media {
            // `DIALOG_MEDIA_BACKDROP_CLASS`: `bg-black/75 backdrop-blur-none`.
            p.media_backdrop
        } else {
            // `dialog-backdrop`: `background` at 60% (64% dark) behind a 4 px blur.
            p.dialog_backdrop
        });
    let scrim = if media {
        scrim
    } else {
        scrim.backdrop_blur(4.0)
    };

    let viewport = if media {
        media_viewport(&options.key, popup)
    } else {
        match options.placement {
            DialogPlacement::Center => centered_viewport(&options.key, popup),
            DialogPlacement::Top => top_viewport(&options.key, options, popup),
        }
    };

    el().key(format!("{}/layer", options.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .w_full()
        .h_full()
        .child(scrim)
        .child(viewport)
}

/// `DialogViewport`: `grid place-items-center p-4`.
fn centered_viewport(key: &str, popup: El) -> El {
    col()
        .key(format!("{key}/viewport"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .padding(16.0)
        .center()
        .child(popup)
}

/// `grid-rows-1 place-items-center px-4 pb-6
/// pt-[calc(--media-dialog-titlebar-height,0px)+1.5rem]`.
/// TODO(t3-ui): the native titlebar height; a desktop window has none.
fn media_viewport(key: &str, popup: El) -> El {
    col()
        .key(format!("{key}/viewport"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .px(16.0)
        .pt(24.0)
        .pb(24.0)
        .center()
        .child(popup)
}

/// `CommandDialogViewport` at desktop widths:
/// `px-4 pt-[max(min(25vh,calc(90vh-26.25rem)),10vh)] pb-[10vh]`, a flex column whose
/// popup sits at the top. `pb-10vh` is the 10% strip outside the popup area; the
/// offset shrinks when the command popup's 26.25 rem no longer fits above it. The
/// popup keeps its natural height inside a reserved slot, so a shorter result list
/// does not move its top edge.
pub(super) fn top_viewport(key: &str, options: &DialogOptions, popup: El) -> El {
    let reserve = options.max_height.unwrap_or(COMMAND_MAX_HEIGHT);
    let offset = el()
        .key(format!("{key}/offset"))
        .w_full()
        // 25vh as a fraction of the 90vh popup area.
        .h_frac(TOP_OFFSET / (1.0 - TOP_BOTTOM_GAP))
        .shrink();
    let slot = col()
        .key(format!("{key}/slot"))
        .w_full()
        .h(reserve)
        .items_center()
        .child(popup);
    col()
        .key(format!("{key}/viewport"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .px(16.0)
        .child(
            col()
                .key(format!("{key}/area"))
                .w_full()
                .h_frac(1.0 - TOP_BOTTOM_GAP)
                .child(offset)
                .child(slot),
        )
}
