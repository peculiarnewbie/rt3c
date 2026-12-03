//! Settings: the modal's two panes and its section nav. Upstream:
//! `apps/web/src/components/settings/SettingsSidebarNav.tsx`,
//! `settingsLayout.tsx`, `SettingsGroup.tsx` and the settings routes' shell in
//! `apps/web/src/routes/_chat.settings.tsx` at `UPSTREAM`.
//!
//! Upstream opens Settings as an `AppRouteModal`: a backdrop over the app, then a 240 pt nav
//! beside a content column whose 48 pt header carries `Settings / <section>` and the close
//! button. Each page's `SettingsPageContainer` scrolls inside the content column. Page bodies
//! here are `Region::SettingsPage` features; this shell lists them, hosts the selected one and
//! draws the dialog around it.
//!
//! Section selection is local UI state: `t3-kernel` has no intent for changing the Settings
//! page yet, so the route keeps `page` from `Intent::OpenSettings` and this slot overrides it
//! while the modal is open. Clearing it on close makes the next `OpenSettings` start at General.

mod icons;
mod nav;
mod page;

use rune::{Color, Cx, El, Shadow, col, el, icon, row, text};
use t3_kernel::{AppState, Feature, Intent, Region, Route, View};
use t3_ui::{palette, type_scale};

pub const FEATURES: &[Feature] = &[Feature {
    id: "settings-shell",
    region: Region::Overlay,
    order: 0,
    view,
}];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("settings-shell-default", |s| {
        s.route = Route::Settings { page: "General" }
    }),
    ("settings-shell-light", |s| {
        s.route = Route::Settings { page: "General" };
        s.dark = false;
    }),
    // A section picked in the nav, before its page feature lands.
    ("settings-shell-appearance", |s| {
        s.route = Route::Settings { page: "General" };
        s.slots.get_mut::<SettingsShellState>().page = Some("Appearance");
    }),
    // No page selected: upstream redirects `/settings` to General, so the shell shows the
    // bare breadcrumb and the empty pane a missing page would leave.
    ("settings-shell-empty", |s| {
        s.route = Route::Settings { page: "" }
    }),
    // A page title with no nav entry and no page feature.
    ("settings-shell-unknown-page", |s| {
        s.route = Route::Settings {
            page: "A page whose feature is not part of this build",
        }
    }),
];

/// UI state only this feature uses: the section chosen in the nav while the modal is open.
#[derive(Default)]
pub struct SettingsShellState {
    pub page: Option<&'static str>,
}

fn view(s: &AppState, cx: &mut Cx<AppState>) -> Option<View> {
    let route_page = match s.route {
        Route::Settings { page } => page,
        _ => return None,
    };
    let page = s
        .slots
        .get::<SettingsShellState>()
        .and_then(|st| st.page)
        .unwrap_or(route_page);
    let p = palette(s.dark);
    let label = nav::label(page);

    // Upstream `AppRouteModal`: the backdrop blurs the app at 4 px and darkens it with the
    // background at 60% (64% in dark), then the popup sits 40 pt in at `lg`.
    // TODO(t3-ui): `--app-modal-*` sizing and `dialog-backdrop`; no modal tokens yet.
    let mut popup = col()
        .key("settings-shell/popup")
        .role("dialog")
        .label("Settings")
        .w_full()
        .h_full()
        .max_w(1280.0)
        .max_h(960.0)
        .radius(16.0)
        .clip_rounded(16.0)
        .fill(p.bg)
        .border(1.0, p.border)
        .border_layout()
        .modal(false, close)
        .child(
            row()
                .key("settings-shell/body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(nav::nav(s, page))
                .child(content(s, cx, page, label)),
        );

    // The modal's popup uses Tailwind's `shadow-2xl/40`, which overrides `dialog-glass`'s own
    // shadow: `0 25px 50px -12px rgb(0 0 0 / 40%)`.
    // TODO(t3-ui): a `shadow-2xl` scale token; the palette has no shadow tokens.
    popup = popup.box_shadow(Shadow {
        y: 25.0,
        blur: 50.0,
        spread: -12.0,
        color: Color::BLACK.alpha(0.4),
        ..Shadow::default()
    });

    Some(
        el().key("settings-shell")
            // The shell appends overlay features after the app body in a flex row; pin this
            // layer to the window so it paints over everything instead of beside the body.
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .padding(40.0)
            .fill(p.bg.alpha(if s.dark { 0.64 } else { 0.60 }))
            .backdrop_blur(4.0)
            .child(popup),
    )
}

/// The right pane: the breadcrumb header and the page itself.
fn content(
    s: &AppState,
    cx: &mut Cx<AppState>,
    page: &'static str,
    label: Option<&'static str>,
) -> El {
    let p = palette(s.dark);
    let mut header = row()
        .key("settings-shell/header")
        .w_full()
        .h(48.0)
        .pl(20.0)
        .pr(8.0)
        .gap(12.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .child(breadcrumb(&p, label));
    if label == Some("General") {
        header = header.child(restore_defaults(&p));
    }
    header = header.child(close_button(&p));

    let body = page_feature(page)
        .and_then(|feature| (feature.view)(s, cx))
        .unwrap_or_else(|| page::not_built(s, page));

    col()
        .key("settings-shell/content")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(p.bg)
        .child(header)
        .child(
            col()
                .key("settings-shell/page")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(body),
        )
}

/// `SettingsBreadcrumb`: `Settings / <section>`, or just `Settings` for a page without a label.
fn breadcrumb(p: &t3_ui::Palette, label: Option<&'static str>) -> El {
    let mut crumbs = row()
        .key("settings-shell/breadcrumb")
        .role("navigation")
        .label("Settings breadcrumb")
        .grow(1.0)
        .min_w(0.0)
        .gap(12.0)
        .center_y();
    if let Some(label) = label {
        crumbs = crumbs
            .child(
                text("Settings")
                    .key("settings-shell/breadcrumb/settings")
                    .font(type_scale::SM_MEDIUM)
                    .color(p.muted_fg),
            )
            .child(
                text("/")
                    .key("settings-shell/breadcrumb/separator")
                    .font(type_scale::SM_MEDIUM)
                    .color(p.muted_fg),
            )
            .child(
                text(label)
                    .key("settings-shell/breadcrumb/current")
                    .role("heading")
                    .font(type_scale::SM_MEDIUM)
                    .color(p.fg)
                    .shrink()
                    .min_w(0.0)
                    .truncate(),
            );
    } else {
        crumbs = crumbs.child(
            text("Settings")
                .key("settings-shell/breadcrumb/current")
                .role("heading")
                .font(type_scale::SM_MEDIUM)
                .color(p.fg),
        );
    }
    crumbs
}

/// `RestoreDeviceDefaultsButton` on the General page: ghost, extra-small, disabled while no
/// setting differs from its default. rt3c has no settings store yet, so it rests disabled.
fn restore_defaults(p: &t3_ui::Palette) -> El {
    row()
        .key("settings-shell/restore-defaults")
        .role("button")
        .label("Restore device defaults")
        .disabled(true)
        .opacity(0.64)
        .h(24.0)
        .px(6.0)
        .gap(6.0)
        .radius(8.0)
        .center_y()
        .child(icon(&icons::ROTATE_CCW, 14.0).color(p.muted_fg))
        .child(
            text("Restore device defaults")
                .font(type_scale::XS_MEDIUM)
                .color(p.fg),
        )
}

/// `AppRouteModalClose`: ghost icon button, 28 pt at the desktop size, with an X.
fn close_button(p: &t3_ui::Palette) -> El {
    el().key("settings-shell/close")
        .role("button")
        .label("Close")
        .focusable(true)
        .size(28.0, 28.0)
        .radius(8.0)
        .center()
        .hover_group()
        .hover_fill(p.accent)
        .press_fill(p.accent)
        .child(icon(&icons::X, 16.0).color(p.muted_fg))
        .on_press(|s: &mut AppState| close(s))
}

fn page_feature(title: &'static str) -> Option<&'static Feature> {
    t3_kernel::registry()
        .iter()
        .find(|feature| match feature.region {
            Region::SettingsPage { title: page } => page == title,
            _ => false,
        })
}

fn close(s: &mut AppState) {
    s.slots.get_mut::<SettingsShellState>().page = None;
    s.send(Intent::CloseSettings);
}
