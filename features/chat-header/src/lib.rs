//! The chat header: the active thread's project and title, plus the floating sidebar toggle
//! while the sidebar is closed. Upstream:
//! `apps/web/src/components/chat/ChatHeader.tsx`, `apps/web/src/components/WorkspaceBreadcrumb.tsx`,
//! `apps/web/src/components/AppSidebarLayout.tsx` (`SidebarControl`) and
//! `apps/web/src/components/WorkspacePageHeader.tsx` at `UPSTREAM`.
//!
//! Upstream's sidebar toggle is not part of the chat header: `SidebarControl` is a fixed,
//! shell-wide control at the window's top-left that layers over whichever pane is below it. It
//! shows whether the sidebar is open or closed; while closed (and the sidebar region is not
//! drawn) it lands over the chat header, so this feature draws it as an overlay and insets the
//! header content to `--workspace-titlebar-content-left`, as upstream's
//! `COLLAPSED_SIDEBAR_TITLEBAR_INSET_CLASS` does. On the no-active-thread screen that inset
//! belongs to `features/no-active-thread`'s page header, which this card may not change, so the
//! overlay repaints that header's left strip with the same inset (see `home_page_header_inset`).
//!
//! The branch is not in the header upstream; it lives in the composer's `BranchToolbar`.
//! Threads have no parent link or share origin in `t3-kernel` yet, and projects carry no favicon
//! or icon data; those parts of the header are left out.

use rune::{Cx, Direction, El, Icon, el, icon, row, text};
use t3_kernel::{AppState, Feature, Intent, Project, Region, Thread, ThreadId, View};
use t3_ui::{Palette, palette, type_scale};

pub const FEATURES: &[Feature] = &[
    Feature {
        id: "chat-header",
        region: Region::ChatHeader,
        order: 0,
        view,
    },
    Feature {
        id: "chat-header-sidebar-trigger",
        region: Region::Overlay,
        order: 0,
        view: sidebar_trigger_layer,
    },
];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("chat-header-default", |_| {}),
    // No thread selected: the header draws nothing (the shell's region placeholder remains).
    ("chat-header-empty", |s| s.route = t3_kernel::Route::Home),
    // Sidebar closed: the toggle floats over the chat header's left inset.
    ("chat-header-sidebar-closed", |s| s.sidebar_open = false),
    // A selected thread with no title: only the project crumb and separator.
    ("chat-header-empty-title", |s| {
        edit_thread(s, "t-1").title.clear()
    }),
    ("chat-header-long-title", |s| {
        edit_thread(s, "t-1").title = "Investigate the intermittent sign-in hydration failure on \
             Safari, Firefox and the embedded webview, then add a regression test that runs the \
             login flow fifty times without a flake"
            .into();
    }),
    // Upstream's title crumb is `flex-1` (zero basis), so a long project name keeps its width and
    // the title truncates; the project only middle-truncates once the title is down to 40 pt.
    ("chat-header-long-project", |s| {
        project_mut(s, "p-web").name =
            "acme-web-customer-dashboard-and-design-system-with-a-very-long-name".into();
        edit_thread(s, "t-1").title = "Investigate the intermittent sign-in hydration failure on \
             Safari, Firefox and the embedded webview"
            .into();
    }),
    ("chat-header-right-panel", |s| s.right_panel_open = true),
];

fn view(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    let id = s.selected_thread()?;
    let thread = s.model.thread(id)?;
    // Upstream shows the project crumb only when the thread has one (`activeProject ? ... : null`).
    let project = s.model.project(&thread.project);
    let p = palette(s.dark);

    let mut crumbs = row()
        .key("chat-header/crumbs")
        .w_full()
        .min_w(0.0)
        .center_y()
        .gap(12.0);

    if let Some(project) = project {
        crumbs = crumbs
            .child(project_crumb(s, project))
            .child(separator(&p, "project"));
    }
    crumbs = crumbs.child(title_crumb(s, thread));

    Some(
        // Upstream header: `h-[var(--workspace-topbar-height)]`, `pl-(--workspace-gutter-start)`
        // (20 at the 1280 snapshot width). The root reserves `pr-24` (96) for the panel layout
        // controls when the right panel is closed, `pr-10` (40) when it is open. While the
        // sidebar is collapsed, `COLLAPSED_SIDEBAR_TITLEBAR_INSET_CLASS` raises `pl` to
        // `--workspace-titlebar-content-left` (12 + 28 + 12) so the floating toggle has room.
        row()
            .key("chat-header")
            .w_full()
            .h(52.0)
            .pl(if s.sidebar_open { 20.0 } else { 52.0 })
            .pr(if s.right_panel_open { 40.0 } else { 96.0 })
            .center_y()
            .fill(p.bg)
            .child(crumbs),
    )
}

/// `SidebarControl`: the shell-wide sidebar toggle, fixed at the window's control inset. Draws
/// only while the sidebar is closed; the sidebar header draws the open-state control at the same
/// spot. `aria-pressed` is false because the sidebar is hidden.
fn sidebar_trigger_layer(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    if s.sidebar_open {
        return None;
    }
    let p = palette(s.dark);
    // The overlay list is laid out after the app body, so pin it over the whole window.
    let mut layer = el()
        .key("chat-header/sidebar-trigger-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    // The no-active-thread page header has the same collapsed-sidebar inset upstream; that
    // feature is outside this card, so repaint its left strip while the sidebar is closed.
    if s.route == t3_kernel::Route::Home && !s.model.projects.is_empty() {
        layer = layer.child(home_page_header_inset(&p));
    }
    Some(layer.child(
        row()
            .key("chat-header/sidebar-trigger")
            .role("button")
            .label("Toggle main sidebar")
            .help("Toggle main sidebar")
            .checked(false)
            .focusable(true)
            .size(28.0, 28.0)
            .shrink()
            .center()
            .radius(8.0)
            .hover_group()
            .hover_fill(p.accent)
            .focus_ring(2.0, -2.0, p.ring)
            .on_press(|s: &mut AppState| s.send(Intent::ToggleSidebar))
            .child(
                icon(&PANEL_LEFT, 16.0)
                    .key("chat-header/sidebar-trigger/icon")
                    .color(p.muted_fg),
            )
            // `--workspace-controls-left` 12 plus `ml-px`, centred in the 52 pt topbar.
            .pin(Some(13.0), Some(12.0), None, None),
    ))
}

/// `WorkspacePageHeader`'s label on `NoActiveThreadState`, inset to
/// `--workspace-titlebar-content-left` as `COLLAPSED_SIDEBAR_TITLEBAR_INSET_CLASS` does. Covered
/// over the page header's own copy (`features/no-active-thread` draws it at the 20 pt gutter)
/// only while the sidebar is closed.
fn home_page_header_inset(p: &Palette) -> El {
    row()
        .key("chat-header/home-page-header-inset")
        .pin(Some(0.0), Some(0.0), None, None)
        // The label is ~96 pt at 14 pt medium; the strip only has to cover it and its inset.
        .w(200.0)
        .h(52.0)
        .pl(52.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .center_y()
        .fill(p.bg)
        .child(
            text("No active thread")
                .key("chat-header/home-page-header-inset/label")
                .font(type_scale::SM_MEDIUM)
                .color(p.muted_fg)
                .opacity(0.6),
        )
}

/// The project crumb: a 14 pt project mark and the name, a button that starts a new thread in
/// the project (`onNewThreadInProject`). Upstream uses the project's favicon or a monogram;
/// `Project` has no icon data yet, so this shows the lucide folder the favicon falls back to.
fn project_crumb(s: &AppState, project: &Project) -> El {
    let p = palette(s.dark);
    let new_thread_project = project.id.clone();
    row()
        .key("chat-header/project")
        .role("button")
        .label(format!("New thread in {}", project.name))
        .gap(6.0)
        .shrink()
        .min_w(0.0)
        .radius(2.0)
        .focusable(true)
        .hover_group()
        .on_press(move |s: &mut AppState| {
            s.send(Intent::NewThread {
                project: new_thread_project.clone(),
            })
        })
        .child(
            icon(&FOLDER_CODE, 14.0)
                .key("chat-header/project-icon")
                .color(p.muted_fg)
                .group_color(p.fg),
        )
        .child(
            text(project.name.clone())
                .key("chat-header/project-name")
                .font(type_scale::SM_MEDIUM)
                .color(p.muted_fg)
                .group_color(p.fg)
                .shrink()
                .min_w(0.0)
                .truncate_middle()
                .dir(Direction::Auto),
        )
}

/// The current crumb: the thread title, truncating with an ellipsis (`WorkspaceBreadcrumbText` is
/// plain `truncate`), plus the menu chevron that
/// upstream reveals on hover. The title button is content-sized in the grown crumb, so the
/// chevron sits just after the text rather than at the header's end. The menu and double-click
/// rename have no kernel support yet.
fn title_crumb(s: &AppState, thread: &Thread) -> El {
    let p = palette(s.dark);
    row()
        .key("chat-header/title")
        .grow(1.0)
        .min_w(40.0)
        .center_y()
        .child(
            row()
                .key("chat-header/title-trigger")
                .shrink()
                .min_w(0.0)
                .center_y()
                .gap(4.0)
                .hover_group()
                .child(
                    text(thread.title.clone())
                        .key("chat-header/title-text")
                        .role("heading")
                        .level(2)
                        .font(type_scale::SM_MEDIUM)
                        .color(p.fg)
                        .shrink()
                        .min_w(0.0)
                        .truncate()
                        .dir(Direction::Auto),
                )
                .child(
                    icon(&CHEVRON_DOWN, 14.0)
                        .key("chat-header/title-chevron")
                        .color(p.muted_fg)
                        .group_opacity(0.0, 1.0),
                ),
        )
}

/// `WorkspaceBreadcrumbSeparator`: a 14 pt `/` in `icon-muted`. `after` names the crumb it
/// follows, so sibling keys stay unique once a parent-thread crumb exists.
fn separator(p: &t3_ui::Palette, after: &str) -> El {
    text("/")
        .key(format!("chat-header/separator/{after}"))
        .font(type_scale::SM)
        .color(p.muted_fg)
}

fn edit_thread<'a>(s: &'a mut AppState, id: &str) -> &'a mut Thread {
    let id = ThreadId(id.into());
    s.model
        .threads
        .iter_mut()
        .find(|t| t.id == id)
        .expect("scene names a fixture thread")
}

fn project_mut<'a>(s: &'a mut AppState, id: &str) -> &'a mut Project {
    let id = t3_kernel::ProjectId(id.into());
    s.model
        .projects
        .iter_mut()
        .find(|p| p.id == id)
        .expect("scene names a fixture project")
}

/// Lucide `folder-code`, the fallback project mark (`ProjectFavicon.tsx`).
static FOLDER_CODE: Icon = Icon {
    name: "chat-header-folder-code",
    view: 24.0,
    body: r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="m10 10-2 2 2 2M14 10l2 2-2 2" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Lucide `panel-left`, the sidebar toggle while the sidebar is closed (`SidebarTrigger`).
static PANEL_LEFT: Icon = Icon {
    name: "chat-header-panel-left",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/></g>"#,
};

/// Lucide `chevron-down`, the title menu's affordance.
static CHEVRON_DOWN: Icon = Icon {
    name: "chat-header-chevron-down",
    view: 24.0,
    body: r#"<path d="m6 9 6 6 6-6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
