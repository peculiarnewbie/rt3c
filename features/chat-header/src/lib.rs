//! The chat header: the active thread's project and title. Upstream:
//! `apps/web/src/components/chat/ChatHeader.tsx` and
//! `apps/web/src/components/WorkspaceBreadcrumb.tsx` at `UPSTREAM`.
//!
//! The branch is not in the header upstream; it lives in the composer's `BranchToolbar`.
//! Threads have no parent link or share origin in `t3-kernel` yet, and projects carry no favicon
//! or icon data; those parts of the header are left out.

use rune::{Cx, Direction, El, Icon, icon, row, text};
use t3_kernel::{AppState, Feature, Intent, Project, Region, Thread, ThreadId, View};
use t3_ui::{palette, type_scale};

pub const FEATURES: &[Feature] = &[Feature {
    id: "chat-header",
    region: Region::ChatHeader,
    order: 0,
    view,
}];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("chat-header-default", |_| {}),
    // No thread selected: the header draws nothing (the shell's region placeholder remains).
    ("chat-header-empty", |s| s.route = t3_kernel::Route::Home),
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
        // Upstream header: `h-[var(--workspace-topbar-height)]`, `pl/pr-(--workspace-gutter)`
        // (20 at the 1280 snapshot width). The root reserves `pr-24` (96) for the panel layout
        // controls when the right panel is closed, `pr-10` (40) when it is open.
        row()
            .key("chat-header")
            .w_full()
            .h(52.0)
            .pl(20.0)
            .pr(if s.right_panel_open { 40.0 } else { 96.0 })
            .center_y()
            .fill(p.bg)
            .child(crumbs),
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

/// Lucide `chevron-down`, the title menu's affordance.
static CHEVRON_DOWN: Icon = Icon {
    name: "chat-header-chevron-down",
    view: 24.0,
    body: r#"<path d="m6 9 6 6 6-6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
