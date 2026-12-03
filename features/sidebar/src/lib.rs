//! Projects and their threads, newest first. Upstream:
//! `apps/web/src/components/Sidebar.tsx` and `apps/web/src/components/sidebar/*` at `UPSTREAM`.
//! This is the worked example for cards: one region, state in a slot, changes as intents.

use rune::{Cx, El, col, row, text};
use t3_kernel::{AppState, Feature, Intent, Region, Thread, ThreadStatus, View};
use t3_ui::{palette, primitives, type_scale};

pub const FEATURES: &[Feature] = &[Feature {
    id: "sidebar",
    region: Region::Sidebar,
    order: 0,
    view,
}];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("sidebar-default", |_| {}),
    ("sidebar-selected", |s| {
        s.route = t3_kernel::Route::Thread(t3_kernel::ThreadId("t-2".into()))
    }),
    ("sidebar-collapsed-project", |s| {
        s.slots
            .get_mut::<SidebarState>()
            .collapsed
            .push("p-api".into())
    }),
];

/// UI state only this feature uses.
#[derive(Default)]
pub struct SidebarState {
    /// Ids of projects whose thread list is folded.
    pub collapsed: Vec<String>,
}

fn view(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    let p = palette(s.dark);
    let collapsed = s
        .slots
        .get::<SidebarState>()
        .map(|st| st.collapsed.as_slice())
        .unwrap_or(&[]);
    let mut list = col().key("sidebar/list").w_full().gap(2.0).px(8.0);
    for project in &s.model.projects {
        let folded = collapsed.contains(&project.id.0);
        let pid = project.id.0.clone();
        let header = row()
            .key(format!("sidebar/project/{}", project.id.0))
            .role("button")
            .label(project.name.clone())
            .w_full()
            .h(28.0)
            .px(8.0)
            .center_y()
            .child(
                text(project.name.clone())
                    .font(type_scale::XS_MEDIUM)
                    .color(p.muted_fg),
            )
            .on_press(move |s: &mut AppState| {
                let st = s.slots.get_mut::<SidebarState>();
                match st.collapsed.iter().position(|c| *c == pid) {
                    Some(i) => {
                        st.collapsed.remove(i);
                    }
                    None => st.collapsed.push(pid.clone()),
                }
            });
        list = list.child(header);
        if folded {
            continue;
        }
        let mut threads: Vec<&Thread> = s.model.threads_in(&project.id).collect();
        threads.sort_by_key(|t| -t.updated_at_ms);
        for thread in threads {
            list = list.child(thread_row(s, thread));
        }
    }
    Some(
        col()
            .key("sidebar")
            .w_full()
            .h_full()
            .fill(p.sidebar)
            .py(8.0)
            .child(list),
    )
}

fn thread_row(s: &AppState, thread: &Thread) -> El {
    let p = palette(s.dark);
    let selected = s.selected_thread() == Some(&thread.id);
    let id = thread.id.clone();
    let dot = match thread.status {
        ThreadStatus::Running => Some(p.primary),
        ThreadStatus::NeedsInput => Some(rune::oklch(0.769, 0.188, 70.08)),
        ThreadStatus::Failed => Some(p.destructive),
        ThreadStatus::Idle => None,
    };
    let mut r = primitives::list_row(&p, selected)
        .key(format!("sidebar/thread/{}", thread.id.0))
        .label(thread.title.clone())
        .child(
            text(thread.title.clone())
                .font(type_scale::SM)
                .color(p.fg)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(relative_time(s.model.now_ms, thread.updated_at_ms))
                .font(type_scale::XS)
                .color(p.muted_fg),
        )
        .on_press(move |s: &mut AppState| s.send(Intent::SelectThread(id.clone())));
    if let Some(color) = dot {
        r = r.child(rune::el().size(6.0, 6.0).radius(3.0).fill(color));
    }
    r
}

/// "now", "5m", "3h", "2d" like upstream `apps/web/src/timestampFormat.ts`'s compact form.
fn relative_time(now_ms: i64, then_ms: i64) -> String {
    let mins = (now_ms - then_ms).max(0) / 60_000;
    match mins {
        0 => "now".into(),
        m if m < 60 => format!("{m}m"),
        m if m < 60 * 24 => format!("{}h", m / 60),
        m => format!("{}d", m / (60 * 24)),
    }
}
