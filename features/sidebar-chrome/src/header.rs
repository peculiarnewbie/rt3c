//! The sidebar header: the sidebar toggle and T3 Code brand above the search / projects /
//! new-thread row. Upstream:
//! `apps/web/src/components/sidebar/SidebarChrome.tsx` (`SidebarChromeHeader`),
//! `apps/web/src/components/sidebar/SidebarThreadHeader.tsx`,
//! `apps/web/src/components/T3Wordmark.tsx` and `apps/web/src/components/ui/sidebar.tsx`
//! (`SidebarTrigger`) at `UPSTREAM`.
//!
//! Geometry: the brand row is the workspace topbar height (52 pt); the row below sits in the
//! sidebar's 8 pt content inset, is 32 pt tall, and adds 8 pt below before the list starts
//! (100 pt total). The brand starts at 52 pt, clear of the titlebar controls upstream reserves
//! space for. The search box and its two icon buttons match `SidebarThreadHeader`.
//!
//! Desktop upstream draws the toggle in a fixed `SidebarControl` layering over the sidebar's
//! top-left, outside this header; at the same coordinates (`--workspace-controls-left` 12 plus
//! `ml-px`) it is drawn here instead. When the sidebar closes, `features/chat-header` draws the
//! same control over the main pane.

use rune::{Cx, El, Key, col, icon, row, text, text_input};
use t3_kernel::{AppState, Intent, View, is_searching};
use t3_ui::{Palette, palette, type_scale};

use crate::ChromeState;
use crate::icons::{PANEL_LEFT_CLOSE, WORDMARK};
use t3_ui::icons;

pub(super) fn view(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    let p = palette(s.dark);
    Some(
        col()
            .key("sidebar-chrome/header")
            .w_full()
            .fill(p.sidebar)
            .child(brand_row(&p))
            .child(tools_row(s, &p)),
    )
}

/// `SidebarChromeHeader`: the sidebar toggle and brand link on the workspace topbar row.
/// Upstream's history buttons only exist in Electron, and the stage backdrop/pill only when an
/// environment is identified, so neither is drawn here.
///
/// The trigger sits at the window's control inset (`--workspace-controls-left` 12 plus the
/// control's `ml-px`) and the brand at `--workspace-titlebar-content-left` (12 + 28 + 12), so
/// the 11 pt between them is the titlebar control gap minus the brand's own leading space.
fn brand_row(p: &Palette) -> El {
    row()
        .key("sidebar-chrome/brand-row")
        .w_full()
        .h(52.0)
        .pl(13.0)
        .pr(12.0)
        .gap(11.0)
        .center_y()
        .child(sidebar_trigger(p))
        .child(
            row()
                .key("sidebar-chrome/brand")
                .role("link")
                .label("T3 Code home")
                .focusable(true)
                .h(28.0)
                .gap(4.0)
                .radius(6.0)
                .center_y()
                .focus_ring(2.0, -2.0, p.primary)
                .child(
                    icon(&WORDMARK, 16.84)
                        .key("sidebar-chrome/wordmark")
                        .color(p.sidebar_fg),
                )
                .child(
                    text("Code")
                        .key("sidebar-chrome/wordmark-code")
                        .font(type_scale::SM_MEDIUM_TIGHT)
                        .color(p.sidebar_muted_fg),
                ),
        )
}

/// `SidebarTrigger` at default settings: `size-[var(--workspace-titlebar-control-size)]` (28 pt),
/// `variant="ghost"`, a 16 pt icon in `--contrast-muted-foreground`, an accent hover and
/// `aria-pressed` true while the sidebar shows. Pressing it toggles the sidebar.
fn sidebar_trigger(p: &Palette) -> El {
    row()
        .key("sidebar-chrome/sidebar-trigger")
        .role("button")
        .label("Toggle main sidebar")
        .help("Toggle main sidebar")
        // `aria-pressed={isOpen}`; this control only draws while the sidebar is open.
        .checked(true)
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
            icon(&PANEL_LEFT_CLOSE, 16.0)
                .key("sidebar-chrome/sidebar-trigger/icon")
                .color(p.muted_fg),
        )
}

/// `SidebarThreadHeader`: a 32 pt search box that grows, then the Projects and New-thread icon
/// buttons at 28 pt. The buttons touch each other; the search box has the row's one 4 pt gap.
fn tools_row(s: &AppState, p: &Palette) -> El {
    let mut search = row()
        .key("sidebar-chrome/search")
        .grow(1.0)
        .min_w(0.0)
        .h(32.0)
        .px(8.0)
        .gap(8.0)
        .radius(6.0)
        .center_y()
        .hover_group()
        .hover_fill(p.sidebar_row_hover)
        // focus-within:ring-1 ring-inset ring-ring/70
        .focus_within_ring(1.0, -1.0, p.sidebar_ring)
        .child(
            icon(&icons::SEARCH, 16.0)
                .key("sidebar-chrome/search-icon")
                .color(p.sidebar_icon)
                .group_color(p.sidebar_fg),
        )
        .child(search_input(s, p));

    if is_searching(&s.sidebar_search)
        || s.slots
            .get::<ChromeState>()
            .is_some_and(ChromeState::is_searching)
    {
        search = search.child(clear_button(p));
    }

    let mut actions = row().key("sidebar-chrome/actions").shrink().center_y();
    // `{hasProjects ? projectScope : null}`
    if !s.model.projects.is_empty() {
        actions = actions.child(projects_button(p));
    }
    actions = actions.child(new_thread_button(s, p));

    row()
        .key("sidebar-chrome/tools")
        .w_full()
        .px(8.0)
        .pt(8.0)
        .pb(8.0)
        .gap(4.0)
        .center_y()
        .child(search)
        .child(actions)
}

fn search_input(s: &AppState, p: &Palette) -> El {
    // `None` until the field is first edited; an empty field renders the same, so there is no
    // need to seed the slot here (views never write state).
    let fallback = rune::TextEdit::default();
    let edit = s
        .slots
        .get::<ChromeState>()
        .map_or(&fallback, |state| &state.search);

    text_input(edit, type_scale::SM_MEDIUM)
        .key("sidebar-chrome/search-input")
        .label("Search threads")
        .grow(1.0)
        .min_w(0.0)
        .single_line()
        .placeholder("Search", p.sidebar_muted_fg)
        .caret_color(p.sidebar_fg)
        .color(p.sidebar_fg)
        .on_edit(|s: &mut AppState| &mut s.slots.get_mut::<ChromeState>().search)
        // Every edit is the sidebar's filter query (upstream `onSearchQueryChange`); the shell
        // also asks the server for message matches, debounced.
        .on_input_change(|s: &mut AppState, _tx| {
            let query = s
                .slots
                .get::<ChromeState>()
                .map(|state| state.search.text.clone())
                .unwrap_or_default();
            s.send(Intent::SetSidebarSearch(query));
        })
        .on_input_key(
            |s: &mut AppState, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
                if event.key == Key::Escape
                    && (is_searching(&s.sidebar_search)
                        || s.slots
                            .get::<ChromeState>()
                            .is_some_and(ChromeState::is_searching))
                {
                    clear_search(s);
                    true
                } else {
                    false
                }
            },
        )
}

/// Upstream's `clearThreadSearch`: empty the field (and so the list) and keep the field focused.
fn clear_search(s: &mut AppState) {
    s.slots.get_mut::<ChromeState>().search.clear();
    s.send(Intent::SetSidebarSearch(String::new()));
}

/// `Button size="icon-micro" variant="ghost-muted"`: a 20 pt clear button inside the field.
fn clear_button(p: &Palette) -> El {
    row()
        .key("sidebar-chrome/search-clear")
        .role("button")
        .label("Clear thread search")
        .help("Clear thread search")
        .focusable(true)
        .size(20.0, 20.0)
        .shrink()
        .center()
        .radius(4.0)
        .hover_group()
        .hover_fill(p.accent)
        .focus_ring(2.0, -2.0, p.primary)
        .on_press_tx(|s: &mut AppState, tx: &mut rune::Tx| {
            clear_search(s);
            tx.focus("sidebar-chrome/search-input", false);
        })
        .child(
            icon(&icons::X, 12.0)
                .key("sidebar-chrome/search-clear-icon")
                .color(p.sidebar_icon)
                .group_color(p.sidebar_fg),
        )
}

/// The Projects scope trigger. Upstream shows the scoped project's favicon, or this folder
/// fallback when nothing is scoped; `Project` has no icon data yet, so the fallback is used.
/// Its menu (`All projects`, each project, `Add project`) filters the list in `Sidebar.tsx`,
/// which this card cannot reach, so the trigger draws without opening a menu.
fn projects_button(p: &Palette) -> El {
    icon_button(p, "sidebar-chrome/projects", "Projects", &icons::FOLDER)
}

/// `New thread`: with one project upstream starts the thread there; with several it opens the
/// new-thread project picker. The picker is the command-palette card, so this sends NewThread
/// for the viewed thread's project (or the first project) instead of opening it.
fn new_thread_button(s: &AppState, p: &Palette) -> El {
    let enabled = !s.model.projects.is_empty();
    let mut button = icon_button(
        p,
        "sidebar-chrome/new-thread",
        "New thread",
        &icons::SQUARE_PEN,
    );
    if enabled {
        button = button.on_press(|s: &mut AppState| {
            let project = s
                .selected_thread()
                .and_then(|id| s.model.thread(id))
                .map(|thread| thread.project.clone())
                .or_else(|| s.model.projects.first().map(|project| project.id.clone()));
            if let Some(project) = project {
                s.send(Intent::NewThread { project });
            }
        });
    } else {
        // disabled:pointer-events-none disabled:opacity-64
        button = button.focusable(false).opacity(0.64);
    }
    button
}

/// `SidebarHeaderIconButton`: 28 pt square, 8 pt radius, a 16 pt icon in the sidebar's icon
/// colour that brightens on hover. Shared by the header's two buttons.
fn icon_button(p: &Palette, key: &str, label: &str, mark: &'static rune::Icon) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .size(28.0, 28.0)
        .shrink()
        .center()
        .radius(8.0)
        .hover_group()
        .hover_fill(p.sidebar_row_hover)
        .focus_ring(2.0, -2.0, p.primary)
        .child(
            icon(mark, 16.0)
                .key(format!("{key}/icon"))
                .color(p.sidebar_icon)
                .group_color(p.sidebar_fg),
        )
}
