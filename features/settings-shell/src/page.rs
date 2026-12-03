//! The content pane's scroll container. Upstream:
//! `SettingsPageContainer` in `apps/web/src/components/settings/settingsLayout.tsx` and
//! `SettingsGroup` in `SettingsGroup.tsx` at `UPSTREAM`.
//!
//! A page body is its own `Region::SettingsPage` feature. Until that feature lands, the shell
//! fills the pane with a quiet note instead of inventing rows the model cannot back.

use rune::{El, ScrollSpec, col, text};
use t3_kernel::AppState;
use t3_ui::{palette, type_scale};

/// `WorkspacePageContainer`'s `readable` width: `max-w-4xl`.
const READABLE_MAX: f32 = 896.0;
/// `WorkspacePageContainer`: `px-6 pt-6 pb-12` at the desktop window size.
const INSET: f32 = 24.0;

/// `SettingsPageContainer`: a vertical scroll viewport with the readable workspace lane.
pub(crate) fn page_with(child: El) -> El {
    col()
        .key("settings-shell/page-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .key("settings-shell/page-lane")
                .w_full()
                .max_w(READABLE_MAX)
                .self_center()
                .gap(24.0)
                .px(INSET)
                .pt(INSET)
                .pb(48.0)
                .child(child),
        )
}

/// The resting state while a page feature is not part of the build.
pub(crate) fn not_built(s: &AppState, page: &str) -> El {
    let p = palette(s.dark);
    let message = if page.is_empty() {
        "This settings page is not built yet.".to_string()
    } else {
        format!("The “{page}” settings page is not built yet.")
    };
    page_with(
        text(message)
            .key("settings-shell/page/not-built")
            .font(type_scale::XS)
            .color(p.muted_fg),
    )
}
