//! Ported from upstream `apps/web/src/components/ui/dialog.tsx`,
//! `apps/web/src/components/ui/alert-dialog.tsx` and
//! `apps/web/src/components/ui/dialog-styles.ts` (T3 Code 23edd5bf83), with the
//! top-anchored viewport from `apps/web/src/components/ui/command.tsx`.
//!
//! A dialog is a popup over a dimmed, blurred window. [`layer`] (and [`alert_layer`])
//! mounts the whole surface as one modal: focus stays inside the popup, Escape
//! dismisses it, a press on the backdrop dismisses it, and focus returns to whatever
//! opened it. Build the body from [`header`], [`title`], [`description`], [`panel`] and
//! [`footer`] (or their `alert_*` twins) and pass it in. [`popup`] draws the same box
//! without the modal or backdrop, for the `ui-gallery` story.
//!
//! The desktop popup is `max-w-lg` (512 px) wide, `rounded-2xl` (16 px), with the
//! `dialog-glass` surface: `background` at 80% over a 12 px backdrop blur, a 1 px
//! border, and upstream's 24/64 px drop shadow. The media variant has no chrome of
//! its own, just the content over a black 75% backdrop.
//!
//! [`DialogPlacement::Center`] is `DialogViewport` (`p-4`, centred). The command
//! palette uses [`DialogPlacement::Top`], which mirrors `CommandDialogViewport` at
//! desktop widths: `px-4`, a top edge at 25% of the window, and a 10% bottom gap once
//! the popup reaches its command-dialog height, so filtering results never moves it.

mod options;
mod parts;
mod story;
mod surface;
#[cfg(test)]
mod tests;

pub use options::{DialogOptions, DialogPlacement, DialogVariant, FooterVariant, PanelSpacing};
pub use parts::{
    action, alert_description, alert_footer, alert_header, close_button, description, footer,
    header, panel, title,
};
pub use story::story;
pub use surface::{alert_layer, alert_popup, layer, popup};

/// Upstream `max-w-lg`: 32 rem.
pub const MAX_WIDTH: f32 = 512.0;
/// Upstream `rounded-2xl`: `--radius` (8 px) + 8 px.
pub const RADIUS: f32 = 16.0;
/// Upstream `p-6`.
const PAD: f32 = 24.0;
/// Upstream `gap-2`.
const GAP: f32 = 8.0;

/// `DialogPopup` versus `AlertDialogPopup`: the role and whether a close button exists.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Dialog,
    Alert,
}

impl Kind {
    pub(super) fn role(self) -> &'static str {
        match self {
            Self::Dialog => "dialog",
            Self::Alert => "alertdialog",
        }
    }
}
