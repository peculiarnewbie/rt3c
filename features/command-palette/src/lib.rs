//! The ⌘K command palette: one dialog over the window that searches actions, projects and
//! threads and starts or opens the chosen row. Upstream (T3 Code at `UPSTREAM`):
//! `apps/web/src/components/CommandPalette.tsx`, `CommandPaletteContent.tsx`,
//! `CommandPaletteResults.tsx` and `CommandPalette.logic.ts`.
//!
//! The shell binds ⌘K (`commandPalette.toggle`) and opens the project picker for `chat.new`
//! ([`open_new_thread_in`]). Features that want to open the palette call [`open`]. The dialog primitive supplies the backdrop,
//! focus trap, Escape and backdrop dismissal; this feature supplies what is inside.

mod filter;
mod icons;
mod logic;
use t3_kernel::palette_search as search;
mod view;

use t3_kernel::{AppState, Feature, Region};

pub use logic::{PaletteState, close, is_open, open};

/// Open the palette straight on the "New thread in…" project picker, as upstream's
/// `openCommandPalette({ open: "new-thread-in" })` (the `OpenNewThreadIn` action) does.
pub fn open_new_thread_in(s: &mut AppState) {
    open(s);
    logic::push_view(s.slots.get_mut::<PaletteState>(), logic::ViewKind::NewThreadIn);
}

pub const FEATURES: &[Feature] = &[Feature {
    id: "command-palette",
    region: Region::Overlay,
    order: 0,
    view: view::view,
}];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("command-palette-default", |s| open(s)),
    ("command-palette-light", |s| {
        s.dark = false;
        open(s);
    }),
    // A query that matches one thread: the Threads group and its description line.
    ("command-palette-search", |s| {
        open(s);
        set_query(s, "flaky");
    }),
    // A query that matches projects and threads: the Projects group lists each project.
    ("command-palette-projects", |s| {
        open(s);
        set_query(s, "acme");
    }),
    // `>` lists only actions, as upstream's actions-only filter does.
    ("command-palette-actions-only", |s| {
        open(s);
        set_query(s, "> settings");
    }),
    // Nothing matches: the empty-state sentence.
    ("command-palette-empty", |s| {
        open(s);
        set_query(s, "qqqqq");
    }),
    // The "New thread in…" project picker pushed over the root list.
    ("command-palette-submenu", |s| {
        open(s);
        logic::push_view(
            s.slots.get_mut::<PaletteState>(),
            logic::ViewKind::NewThreadIn,
        );
    }),
    // A submenu query with a match, and showing the Backspace/Back hint.
    ("command-palette-submenu-search", |s| {
        open(s);
        logic::push_view(
            s.slots.get_mut::<PaletteState>(),
            logic::ViewKind::NewThreadIn,
        );
        set_query(s, "acme");
    }),
    // Titles longer than a row: every line truncates rather than wrapping.
    ("command-palette-long-text", long_text),
    // More rows than fit: the list virtualises and scrolls.
    ("command-palette-many-items", many_items),
];

fn set_query(s: &mut AppState, query: &str) {
    s.slots.get_mut::<PaletteState>().set_query(query);
}

fn long_text(s: &mut AppState) {
    for project in &mut s.model.projects {
        project.name = format!("{}-with-an-unusually-long-monorepo-name", project.name);
    }
    for thread in &mut s.model.threads {
        thread.title = format!(
            "{} so the row keeps going well past the palette's right edge",
            thread.title
        );
        thread.branch = Some(format!(
            "feature/{}-and-a-long-descriptive-branch-name",
            thread.id.0
        ));
    }
    open(s);
}

fn many_items(s: &mut AppState) {
    let titles = [
        "Refactor the session store",
        "Add retries to the uploader",
        "Investigate slow cold starts",
        "Document the release process",
    ];
    for n in 0..24 {
        let project = t3_kernel::Project {
            id: t3_kernel::ProjectId(format!("p-many-{n}")),
            name: format!("acme-service-{n:02}"),
            path: format!("~/code/acme-service-{n:02}"),
        };
        s.model.projects.push(project.clone());
        for j in 0..10 {
            s.model.threads.push(t3_kernel::fixture::thread(
                &format!("t-many-{n}-{j}"),
                &project.id.0,
                &format!("{} #{n}-{j}", titles[(n + j) % titles.len()]),
                t3_kernel::ThreadStatus::Idle,
                7 + (n * 10 + j) as i64 * 11,
            ));
        }
    }
    open(s);
    set_query(s, "acme");
}
