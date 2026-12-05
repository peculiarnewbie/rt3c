//! The sidebar's search results, shown in place of the sections while the search field has a
//! query. Upstream (at `UPSTREAM`): `SidebarSearchResultRow` in
//! `apps/web/src/components/sidebar/SidebarThreadRow.tsx`, the results list and its empty state
//! in `apps/web/src/components/Sidebar.tsx`, and `searchSidebarThreads` in `Sidebar.logic.ts`
//! (ported to `t3_kernel::search_sidebar_threads`).
//!
//! The row is a 36 pt line: the project mark, the title, and the activity time. Upstream also
//! prints a pull-request number when the query matches one and a "You:"/"Agent:" excerpt on
//! rows listed only for a message match; the model carries neither the pull-request links nor
//! the server's snippets, so those parts are left out. The list is not virtualized upstream, and
//! result sets are short, so it is drawn row by row here too.

use rune::{Color, Current, El, col, row, text};
use t3_kernel::{AppState, Intent, Thread};
use t3_ui::{Palette, palette, type_scale};

use crate::actions::{self, Event};
use crate::rows::{project_mark, tnum};
use crate::status::{accessibility_label, compact_time};

/// `min-h-9`: the result row's height.
const ROW_HEIGHT: f32 = 36.0;
/// The sidebar's horizontal content inset, as the group around the list.
const CONTENT_INSET: f32 = 8.0;

/// The results list, or upstream's empty text when no thread matches.
pub fn view(s: &AppState, viewport_h: f32) -> El {
    let p = palette(s.dark);
    let results = t3_kernel::search_sidebar_threads(
        &s.model.threads,
        &s.sidebar_search,
        s.sidebar_search_content_matches(),
        s.model.now_ms,
    );
    if results.is_empty() {
        return content(viewport_h)
            .key("sidebar/search-empty")
            .child(empty_text(&p));
    }
    let mut list = content(viewport_h)
        .key("sidebar/search-results")
        .role("listbox")
        .label("Thread search results")
        .gap(1.0);
    for (index, thread) in results.all().enumerate() {
        let active = s.selected_thread() == Some(&thread.id);
        // Upstream auto-highlights the first result until the pointer or an arrow key moves it;
        // only the open thread counts otherwise here (no result keyboard navigation yet).
        list = list.child(result_row(s, &p, thread, index == 0, active));
    }
    list
}

/// The group around a list (`p-[var(--sidebar-content-inset)]`), tall enough for the viewport so
/// short result sets still fill the sidebar and the empty text can sit at its top.
fn content(viewport_h: f32) -> El {
    col()
        .w_full()
        .min_h(viewport_h)
        .px(CONTENT_INSET)
        .pb(CONTENT_INSET)
}

/// Upstream's `<p role="status" class="px-2 py-6 text-center text-xs text-sidebar-muted-foreground">`.
fn empty_text(p: &Palette) -> El {
    col()
        .key("sidebar/search-empty-text")
        .role("status")
        .w_full()
        .px(8.0)
        .py(24.0)
        .center()
        .child(
            text("No threads found")
                .font(type_scale::XS)
                .color(p.sidebar_muted_fg),
        )
}

/// `SidebarSearchResultRow`: `bg-sidebar-row-active` while highlighted or open, a hover fill
/// otherwise, the project mark, the title and the relative activity time. Pressing it opens the
/// thread; a right-click opens the thread's context menu with rename disabled, as upstream.
fn result_row(s: &AppState, p: &Palette, thread: &Thread, highlighted: bool, active: bool) -> El {
    let selected = highlighted || active;
    let settled = thread.settled;
    let fill = if selected {
        p.sidebar_row_active
    } else {
        Color::TRANSPARENT
    };
    let project = s.model.project(&thread.project);
    let id = thread.id.clone();
    let menu_id = thread.id.clone();

    let mut body = row().w_full().h(ROW_HEIGHT).px(10.0).gap(10.0).center_y();
    if let Some(project) = project {
        let mut mark = project_mark(p, project);
        if settled && !selected {
            // `opacity-40 grayscale` until the row is hovered; there is no grayscale filter, so
            // only the fade is drawn.
            // TODO(t3-ui): a grayscale image/texture filter.
            mark = mark.group_opacity(0.4, 1.0);
        }
        body = body.child(mark);
    }
    body = body.child(
        row()
            .grow(1.0)
            .min_w(0.0)
            .gap(10.0)
            .center_y()
            .child(title(p, thread, selected))
            .child(
                row().min_w(32.0).justify_end().center_y().child(
                    text(compact_time(s.model.now_ms, thread.updated_at_ms))
                        .font(tnum(type_scale::XS))
                        .color(p.muted_fg)
                        .opacity(0.55),
                ),
            ),
    );

    let label = accessibility_label(&thread.title, None, project.map(|p| p.name.as_str()));
    let mut out = body
        .key(format!("sidebar/thread/{}", thread.id.0))
        .role("option")
        .label(label)
        .radius(6.0)
        .fill(fill)
        .hover_fill(if selected { fill } else { p.sidebar_row_hover })
        .hover_group()
        .on_press(move |s: &mut AppState| s.send(Intent::SelectThread(id.clone())))
        .on_secondary_press(move |s: &mut AppState, press, _| {
            let presets = actions::snooze_presets(s);
            actions::apply(
                s,
                Event::OpenMenu {
                    thread: menu_id.clone(),
                    at: [press.x, press.y],
                    presets,
                    from_search: true,
                },
            );
        });
    if active {
        // `resolveSidebarRowAccessibility`'s `aria-current="page"`.
        out = out.current(Current::Page);
    }
    out
}

/// The row title: `text-sm font-medium` normally, `font-normal` when the thread is settled; a
/// settled row's title takes `text-secondary-label/70` until it is highlighted or open, and the
/// row's hover brightens it to the foreground.
fn title(p: &Palette, thread: &Thread, highlighted: bool) -> El {
    let font = if thread.settled {
        type_scale::SM
    } else {
        type_scale::SM_MEDIUM
    };
    let mut out = text(thread.title.clone())
        .font(font)
        .color(p.sidebar_fg)
        .truncate()
        .grow(1.0)
        .min_w(0.0);
    if thread.settled && !highlighted {
        out = out
            .color(p.sidebar_secondary_label)
            .opacity(0.7)
            .group_color(p.sidebar_fg);
    }
    out
}
