//! The thread list in the left column: three-line thread cards for Pinned and Active threads,
//! then the Working, Snoozed and Settled shelves at the foot, with each row's hover snooze/settle
//! controls, its context menu and inline rename. While the search field above the list has a
//! query, the list becomes the ranked search results ([`search`]) instead. Upstream (at
//! `UPSTREAM`): `apps/web/src/components/Sidebar.tsx` (the list under `SidebarGroup`, default
//! mode), `Sidebar.logic.ts`, `sidebar/SidebarThreadRow.tsx`, `threadActionMenu.logic.ts`,
//! `sidebar/SidebarListMarkers.tsx`, `ui/collapsible-section-header.tsx`. The header above the
//! list (search, new thread) and the footer belong to other cards.

pub mod actions;
mod icons;
pub mod layout;
mod menu_view;
mod rename;
mod row_controls;
mod rows;
mod search;
pub mod sections;
mod shelf;
pub mod status;
mod thread_menu;

use std::rc::Rc;

use rune::{Cx, El, GrowthSpec, ScrollSpec, col, el, text};
use t3_kernel::{AppState, Feature, Region, View, fixture};
use t3_ui::{palette, type_scale};

use crate::layout::default_layout;
use crate::sections::{Section, partition};

pub const FEATURES: &[Feature] = &[
    Feature {
        id: "sidebar",
        region: Region::Sidebar,
        order: 0,
        view,
    },
    // The row menus and the delete alert portal over the whole window, as upstream's Base UI
    // menus and `api.dialogs.confirm` do; they draw last among the overlays.
    Feature {
        id: "sidebar-actions",
        region: Region::Overlay,
        order: 10,
        view: overlay,
    },
];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("sidebar-default", |_| {}),
    ("sidebar-selected", |s| {
        s.route = t3_kernel::Route::Thread(t3_kernel::ThreadId("t-2".into()))
    }),
    // The card's own scenes.
    ("sidebar-sections-default", |_| {}),
    ("sidebar-sections-expanded", expand_all),
    // The open thread is Settled: its collapsed shelf still lists it (`routeThreadOnly`).
    ("sidebar-sections-settled-open", |s| {
        s.route = t3_kernel::Route::Thread(t3_kernel::ThreadId("t-5".into()))
    }),
    ("sidebar-sections-statuses", statuses),
    ("sidebar-sections-statuses-light", |s| {
        statuses(s);
        s.dark = false;
    }),
    ("sidebar-sections-empty", |s| s.model.threads.clear()),
    ("sidebar-sections-no-projects", |s| {
        s.model.threads.clear();
        s.model.projects.clear();
    }),
    ("sidebar-sections-long-text", long_text),
    ("sidebar-sections-many", many),
    // A card under the pointer: its snooze and settle controls take the time's place.
    ("sidebar-row-actions-hover", |s| {
        actions::apply(
            s,
            actions::Event::Hover {
                thread: t3_kernel::ThreadId("t-2".into()),
                inside: true,
            },
        );
    }),
    // The snooze button's menu, resolved when it opens.
    ("sidebar-row-actions-snooze-menu", |s| {
        let presets = actions::snooze_presets(s);
        actions::apply(
            s,
            actions::Event::OpenSnooze {
                thread: t3_kernel::ThreadId("t-2".into()),
                presets,
            },
        );
    }),
    // A right-click on the active card's third row.
    ("sidebar-row-actions-context-menu", |s| {
        let presets = actions::snooze_presets(s);
        actions::apply(
            s,
            actions::Event::OpenMenu {
                thread: t3_kernel::ThreadId("t-2".into()),
                at: [120.0, 320.0],
                presets,
                from_search: false,
            },
        );
    }),
    // The inline title editor, opened on the same card.
    ("sidebar-row-actions-rename", |s| {
        let title = s
            .model
            .thread(&t3_kernel::ThreadId("t-2".into()))
            .map(|thread| thread.title.clone())
            .unwrap_or_default();
        actions::apply(
            s,
            actions::Event::StartRename {
                thread: t3_kernel::ThreadId("t-2".into()),
                title,
            },
        );
    }),
    // Delete's alert dialog, before the thread goes.
    ("sidebar-row-actions-delete-confirm", |s| {
        actions::apply(
            s,
            actions::Event::AskDelete {
                thread: t3_kernel::ThreadId("t-2".into()),
            },
        );
    }),
    // The context menu on the light theme.
    ("sidebar-row-actions-light", |s| {
        s.dark = false;
        let presets = actions::snooze_presets(s);
        actions::apply(
            s,
            actions::Event::OpenMenu {
                thread: t3_kernel::ThreadId("t-2".into()),
                at: [120.0, 320.0],
                presets,
                from_search: false,
            },
        );
    }),
];

/// UI state only this feature uses: which shelves are open (upstream keeps these in
/// localStorage, all closed at first) and how far the Settled shelf is paged.
#[derive(Default)]
pub struct SidebarState {
    pub working_expanded: bool,
    pub snoozed_expanded: bool,
    pub settled_expanded: bool,
    /// Settled rows listed past the first page (upstream `settledTail.count` beyond its start).
    pub settled_more: usize,
    /// The row modes: hover, its snooze menu, the context menu, inline rename and delete confirm.
    pub actions: actions::State,
}

/// `SETTLED_TAIL_INITIAL_COUNT` and `SETTLED_TAIL_PAGE_COUNT`.
const SETTLED_INITIAL: usize = 10;
const SETTLED_PAGE: usize = 25;
/// A card at the default layout with all three lines, plus its `py-0.5`.
const CARD_ESTIMATE: f32 = 82.0;
/// The sidebar footer (`features/sidebar-chrome`) is pinned over the region's bottom. Upstream's
/// list viewport is the footer's flex sibling, so it ends above it: the footer is its `pt-1 pb-2`
/// around a 32 pt icon row. Without the reserve the shelves are pushed 44 pt below web and the
/// last one (Settled) hides under the footer.
const FOOTER_HEIGHT: f32 = 44.0;

/// The window-root layer for the thread row's menus and the delete alert.
fn overlay(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    menu_view::view(s)
}

fn view(s: &AppState, cx: &mut Cx<AppState>) -> Option<View> {
    let p = palette(s.dark);
    let now = s.model.now_ms;
    let st = s.slots.get::<SidebarState>();
    let open = |f: fn(&SidebarState) -> bool| st.is_some_and(f);
    let viewport_h = cx
        .layout_size("sidebar/scroll")
        .map(|[_, h]| h)
        .unwrap_or(0.0);
    // Upstream swaps the whole list for its search results, keeping only the header above it.
    if t3_kernel::is_searching(&s.sidebar_search) {
        return Some(scaffold(&p, search::view(s, viewport_h)));
    }
    let part = partition(&s.model.threads, now);
    let route = s.selected_thread();
    // A closed shelf still lists the open thread (`routeThreadOnly`).
    let shown = |list: &[&t3_kernel::Thread], expanded: bool| -> Vec<usize> {
        list.iter()
            .filter(|t| expanded || Some(&t.id) == route)
            .map(|t| index_of(s, t))
            .collect()
    };

    // Pinned then Active cards, in one virtual list.
    let cards: Rc<Vec<usize>> = Rc::new(
        part.pinned
            .iter()
            .chain(&part.active)
            .map(|t| index_of(s, t))
            .collect(),
    );
    let layout = Rc::new(default_layout());
    let (keys, build) = (cards.clone(), cards.clone());
    let main = col()
        .key("sidebar/cards")
        .w_full()
        .gap(1.0)
        .growth(GrowthSpec::default())
        .virtual_rows(
            cards.len(),
            CARD_ESTIMATE,
            move |s: &AppState, i| s.model.threads[keys[i]].id.0.as_str().into(),
            move |s: &AppState, i| rows::card(s, &s.model.threads[build[i]], &layout),
        );

    let viewport_h = cx
        .layout_size("sidebar/scroll")
        .map(|[_, h]| h)
        .unwrap_or(0.0);
    // `SidebarContent` drops the first group's top padding when it has a fixed header
    // (`fixedHeader && [&>[data-sidebar=group]:first-child]:pt-0`): the search group above
    // already ends in 8 pt, and adding another 8 here would start the list 8 pt below web.
    let mut list = col()
        .key("sidebar/list")
        .w_full()
        .min_h(viewport_h)
        .px(8.0)
        .pb(8.0)
        .child(main);
    if part.is_empty() {
        list = list.child(empty_state(s));
    } else {
        // `mt-auto` on the first shelf: the shelves sit at the foot of the list.
        list = list.child(el().key("sidebar/gap").w_full().grow(1.0));
        let mut shelves = col().key("sidebar/shelves").w_full().gap(1.0);
        if !part.working.is_empty() {
            let expanded = open(|st| st.working_expanded);
            shelves = shelves.child(shelf::header(
                &p,
                "working",
                "Working",
                part.working.len(),
                expanded,
                |st| st.working_expanded = !st.working_expanded,
            ));
            for i in shown(&part.working, expanded) {
                shelves = shelves.child(rows::card(s, &s.model.threads[i], &default_layout()));
            }
        }
        if !part.snoozed.is_empty() {
            let expanded = open(|st| st.snoozed_expanded);
            shelves = shelves.child(shelf::header(
                &p,
                "snoozed",
                "Snoozed",
                part.snoozed.len(),
                expanded,
                |st| st.snoozed_expanded = !st.snoozed_expanded,
            ));
            for i in shown(&part.snoozed, expanded) {
                shelves = shelves.child(rows::slim(s, &s.model.threads[i], Section::Snoozed));
            }
        }
        let expanded = open(|st| st.settled_expanded);
        shelves = shelves.child(shelf::header(
            &p,
            "settled",
            "Settled",
            part.settled.len(),
            expanded,
            |st| st.settled_expanded = !st.settled_expanded,
        ));
        let limit = SETTLED_INITIAL + st.map_or(0, |st| st.settled_more);
        let mut visible: Vec<&t3_kernel::Thread> =
            part.settled.iter().take(limit).copied().collect();
        if let Some(open) = part
            .settled
            .iter()
            .skip(limit)
            .find(|t| Some(&t.id) == route)
        {
            visible.push(open);
        }
        let hidden = part.settled.len().saturating_sub(visible.len());
        for i in shown(&visible, expanded) {
            shelves = shelves.child(rows::slim(s, &s.model.threads[i], Section::Settled));
        }
        if expanded && hidden > 0 {
            shelves = shelves.child(shelf::show_more(&p, hidden.min(SETTLED_PAGE), |st| {
                st.settled_more += SETTLED_PAGE
            }));
        }
        list = list.child(shelves);
    }

    Some(scaffold(&p, list))
}

/// The sidebar column and its scroller around the list (or the search results). The footer
/// (`features/sidebar-chrome`) is pinned over the region's bottom.
fn scaffold(p: &t3_ui::Palette, content: El) -> El {
    col()
        .key("sidebar")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pb(FOOTER_HEIGHT)
        .fill(p.sidebar)
        .child(
            col()
                .key("sidebar/scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(content),
        )
}

fn index_of(s: &AppState, t: &t3_kernel::Thread) -> usize {
    s.model
        .threads
        .iter()
        .position(|x| x.id == t.id)
        .expect("partitioned threads come from the model")
}

/// What the list says with no threads: "No threads yet", or "No projects yet" with nothing to
/// start one in.
fn empty_state(s: &AppState) -> El {
    let p = palette(s.dark);
    let label = if s.model.projects.is_empty() {
        // Upstream adds an "Add project" button that opens the command palette; there is no
        // intent for that yet.
        "No projects yet"
    } else {
        "No threads yet"
    };
    col()
        .key("sidebar/empty")
        .w_full()
        .px(8.0)
        .py(24.0)
        .gap(8.0)
        .center()
        .child(
            text(label)
                .font(type_scale::XS)
                .color(p.muted_fg)
                .opacity(0.6),
        )
}

fn expand_all(s: &mut AppState) {
    let st = s.slots.get_mut::<SidebarState>();
    st.working_expanded = true;
    st.snoozed_expanded = true;
    st.settled_expanded = true;
}

/// Every status a card can show, with the Working shelf open.
fn statuses(s: &mut AppState) {
    s.model.threads.extend(fixture::status_showcase());
    s.route = t3_kernel::Route::Home;
    expand_all(s);
}

fn long_text(s: &mut AppState) {
    for p in &mut s.model.projects {
        p.name = format!("{}-with-a-very-long-monorepo-package-name", p.name);
    }
    for t in &mut s.model.threads {
        t.title = format!(
            "{} so the title runs well past the edge of the sidebar column",
            t.title
        );
        t.environment_label = "build-box-with-a-long-hostname.internal.example".into();
    }
    expand_all(s);
}

/// Hundreds of active threads (a virtual list) and a long Settled shelf that pages.
fn many(s: &mut AppState) {
    let titles = [
        "Refactor the session store",
        "Add retries to the uploader",
        "Investigate slow cold starts",
        "Document the release process",
    ];
    for n in 0..240 {
        let mut t = fixture::thread(
            &format!("t-many-{n}"),
            if n % 3 == 0 { "p-api" } else { "p-web" },
            &format!("{} #{n}", titles[n % titles.len()]),
            t3_kernel::ThreadStatus::Idle,
            7 + n as i64 * 37,
        );
        if n >= 200 {
            t.settled = true;
        }
        s.model.threads.push(t);
    }
    s.slots.get_mut::<SidebarState>().settled_expanded = true;
}
