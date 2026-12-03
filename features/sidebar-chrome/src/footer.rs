//! The sidebar footer: the utility icon row at the bottom of the sidebar.
//! Upstream: `apps/web/src/components/sidebar/SidebarChrome.tsx` (`SidebarChromeFooter`,
//! `SidebarUtilityMenu`) and `apps/web/src/components/ui/sidebar.tsx` (`SidebarFooter`,
//! `SidebarMenu`) at `UPSTREAM`.
//!
//! Upstream's footer is `pt-4 pb-8` around a 32 pt row of icon buttons with 4 pt gaps:
//! Settings, Pull requests, Issues and Usage, plus any undo notice and update pills (none
//! without their state). Its host is the list's flex sibling, so the list viewport ends where
//! the footer begins. Here the footer is a later feature in the same region, pinned to the
//! bottom; it paints the sidebar surface so rows that overflow run behind and stop at it.

use rune::{Cx, El, icon, row};
use t3_kernel::{AppState, Intent, View};
use t3_ui::{Palette, palette};

use crate::icons;

pub(super) fn view(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    let p = palette(s.dark);
    Some(
        row()
            .key("sidebar-chrome/footer")
            // Pinned to the region's bottom, out of the flow after the thread list.
            .pin(Some(0.0), None, Some(0.0), Some(0.0))
            .h(44.0)
            .px(8.0)
            .pt(4.0)
            .pb(8.0)
            .fill(p.sidebar)
            .child(
                row()
                    .key("sidebar-chrome/footer/menu")
                    .w_full()
                    .h(32.0)
                    .gap(4.0)
                    .center_y()
                    .child(settings_button(&p))
                    .child(utility_button(
                        &p,
                        "sidebar-chrome/footer/pull-requests",
                        "Pull requests",
                        &icons::PULL_REQUEST,
                    ))
                    .child(utility_button(
                        &p,
                        "sidebar-chrome/footer/issues",
                        "Issues",
                        &icons::ISSUE,
                    ))
                    .child(utility_button(
                        &p,
                        "sidebar-chrome/footer/usage",
                        "Usage",
                        &icons::USAGE,
                    )),
            ),
    )
}

/// Settings opens the settings modal. Upstream's other utility buttons navigate to pages the
/// kernel has no route or intent for yet, so they draw and focus but do nothing.
fn settings_button(p: &Palette) -> El {
    utility_button(
        p,
        "sidebar-chrome/footer/settings",
        "Settings",
        &icons::SETTINGS,
    )
    .on_press(|s: &mut AppState| s.send(Intent::OpenSettings))
}

/// `SidebarMenuButton size="icon"`: 32 pt square, 8 pt radius, a 16 pt icon in the sidebar's
/// icon colour that brightens on hover.
fn utility_button(p: &Palette, key: &str, label: &str, mark: &'static rune::Icon) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .size(32.0, 32.0)
        .shrink()
        .center()
        .radius(8.0)
        .hover_group()
        .hover_fill(p.sidebar_row_hover)
        .focus_ring(2.0, -2.0, p.primary)
        .child(
            icon(mark, 16.0)
                .key(format!("{key}/icon"))
                // TODO(t3-ui): --sidebar-icon-color (muted at 85% over the sidebar).
                .color(p.sidebar_muted_fg)
                .group_color(p.sidebar_fg),
        )
}
