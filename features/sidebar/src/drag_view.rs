//! The carried card, its drop-verb badge, and the Pinned/Active boundary markers a drag shows.
//! Upstream `apps/web/src/components/sidebar/SidebarThreadRow.tsx` (`dropVerbBadge`, the lifted
//! row) and `SidebarListMarkers.tsx` (`SidebarDragBoundary`, `SidebarSectionPlaceholder`), at
//! `UPSTREAM`. The state and geometry live in [`crate::drag`].

use rune::{El, col, el, row, text};
use t3_kernel::{AppState, SidebarDropVerb, SidebarListItem, SidebarSection, Thread, ThreadId};
use t3_ui::{Palette, type_scale};

use crate::drag::{
    ACTIVE_LABEL_OFFSET, CARD_HEIGHT, CARD_INSET, FOOTER_RESERVE, PINNED_LABEL_OFFSET,
    PLACEHOLDER_HEIGHT, Rect, State,
};
use crate::sections::Partition;

/// A virtual-list row: a Pinned or Active card. The carried card stays mounted with its slot
/// kept (upstream's sortable item keeps its height), drawn transparent under the floating
/// preview; replacing it would unmount the element that owns the drag.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub thread: ThreadId,
    pub section: SidebarSection,
    pub carried: bool,
}

/// The Pinned and Active half of `sidebarListItemsFresh`, in drawing order.
pub fn rows(part: &Partition, state: &State) -> Vec<Row> {
    let dragged = state.is_dragging().then(|| state.thread()).flatten();
    part.pinned
        .iter()
        .map(|t| Row {
            thread: t.id.clone(),
            section: SidebarSection::Pinned,
            carried: dragged == Some(&t.id),
        })
        .chain(part.active.iter().map(|t| Row {
            thread: t.id.clone(),
            section: SidebarSection::Active,
            carried: dragged == Some(&t.id),
        }))
        .collect()
}

/// A virtual-list key's element: a card, transparent while it is the carried one.
pub fn row_view(s: &AppState, row: &Row, layout: &crate::layout::Layout) -> El {
    let Some(thread) = s.model.thread(&row.thread) else {
        return el();
    };
    let section = match row.section {
        SidebarSection::Pinned => crate::sections::Section::Pinned,
        SidebarSection::Active => crate::sections::Section::Active,
        _ => crate::sections::Section::Working,
    };
    let card = crate::rows::card(s, thread, layout, section);
    if row.carried { card.opacity(0.0) } else { card }
}

/// The virtual-list key for a row.
pub fn row_key(row: &Row) -> String {
    row.thread.0.clone()
}

/// The Pinned and Active boundary labels, and an empty section's hint, drawn over the list at
/// the positions upstream projects them into. They are overlays here so no row moves while a
/// pointer is already dragging (the differences are listed in the card's notes).
pub fn markers(
    s: &AppState,
    part: &Partition,
    state: &State,
    target_section: Option<SidebarSection>,
) -> Option<El> {
    let State::Dragging { rects, cards, .. } = state else {
        return None;
    };
    let cards = (*cards)?;
    let first = |list: &[&Thread]| -> Option<Rect> {
        list.iter().find_map(|t| {
            rects.iter().find_map(|(item, rect)| match item {
                SidebarListItem::Thread { thread, .. } if thread == &t.id => Some(*rect),
                _ => None,
            })
        })
    };
    let pinned_top = first(&part.pinned).or_else(|| first(&part.active));
    let active_top = first(&part.active);
    let pinned_target = target_section == Some(SidebarSection::Pinned);
    let active_target = target_section == Some(SidebarSection::Active);
    let p = t3_ui::palette(s.dark);
    let mut overlay = col()
        .key("sidebar/drag-markers")
        .absolute(0.0, 0.0)
        .w_full()
        .h(0.0);
    if let Some(rect) = pinned_top {
        overlay = overlay.child(boundary(
            &p,
            "Pinned",
            rect[1] - cards[1] - CARD_INSET + PINNED_LABEL_OFFSET - 8.0,
            pinned_target,
        ));
    }
    if let Some(rect) = active_top {
        let y = rect[1] - cards[1] - CARD_INSET - ACTIVE_LABEL_OFFSET - 8.0;
        overlay = overlay.child(boundary(&p, "Active", y, active_target));
    } else if let Some(rect) = pinned_top {
        // No Active rows: the boundary and its hint sit under the last Pinned row.
        let y = rect[1] - cards[1] - CARD_INSET + CARD_HEIGHT - ACTIVE_LABEL_OFFSET - 8.0;
        overlay = overlay.child(boundary(&p, "Active", y, active_target));
    }
    // `showHint`: an empty Active section, or the section's only row carried away to another.
    let dragged_section = match state {
        State::Dragging { section, .. } => Some(*section),
        _ => None,
    };
    let hint = part.active.is_empty()
        || (dragged_section == Some(SidebarSection::Active)
            && part.active.len() == 1
            && target_section.is_some()
            && target_section != Some(SidebarSection::Active));
    if hint {
        let y = active_top
            .map(|rect| rect[1] - cards[1] + CARD_INSET)
            .or_else(|| pinned_top.map(|rect| rect[1] - cards[1] + CARD_INSET + CARD_HEIGHT + 1.0));
        if let Some(y) = y {
            overlay = overlay.child(
                row()
                    .absolute(2.0, y)
                    .w_full()
                    .h(PLACEHOLDER_HEIGHT)
                    .radius(6.0)
                    // TODO(t3-ui): `bg-primary/5` on the target hint; the palette has no
                    // primary flattened over the sidebar.
                    .border(
                        1.0,
                        if active_target {
                            p.primary
                        } else {
                            p.sidebar_fg
                        },
                    )
                    .border_dash(3.0, 3.0)
                    .center()
                    .child(
                        text("Active")
                            .font(type_scale::XS)
                            .color(if active_target {
                                p.primary
                            } else {
                                p.sidebar_fg
                            })
                            .opacity(if active_target { 1.0 } else { 0.8 }),
                    ),
            );
        }
    }
    Some(overlay)
}

/// One boundary label and its hairline, in the list's coordinates.
fn boundary(p: &Palette, label: &'static str, y: f32, target: bool) -> El {
    let color = if target { p.primary } else { p.sidebar_fg };
    row()
        .absolute(2.0, y)
        .w_full()
        .h(16.0)
        .px(8.0)
        .gap(8.0)
        .radius(2.0)
        .fill(p.sidebar)
        .center_y()
        .child(
            text(label)
                .font(type_scale::XS_MEDIUM)
                .color(color)
                .opacity(if target { 1.0 } else { 0.8 }),
        )
        .child(
            el().h(1.0)
                .grow(1.0)
                .fill(color)
                .opacity(if target { 0.5 } else { 0.25 }),
        )
}

/// The destination badge on the lifted card (`dropVerbBadge` in `SidebarThreadRow.tsx`): what
/// releasing here would do, in the card's status slot.
pub fn drop_badge(p: &Palette, verb: SidebarDropVerb) -> El {
    let label = match verb {
        SidebarDropVerb::Pin => "Pin",
        SidebarDropVerb::Unpin => "Unpin",
        SidebarDropVerb::Settle => "Settle",
        SidebarDropVerb::Unsettle => "Un-settle",
        SidebarDropVerb::Wake => "Wake",
    };
    let mut badge = row()
        .h(20.0)
        .px(6.0)
        .gap(4.0)
        .radius(4.0)
        // TODO(t3-ui): `border-primary/40` and `bg-primary/10`; the palette has neither
        // flattened over the sidebar, so the badge uses the solid primary edge and no fill.
        .border(1.0, p.primary)
        .center_y();
    // TODO(t3-ui): `pin-off` for Unpin; the icon set has no crossed-out pin yet.
    let glyph = match verb {
        SidebarDropVerb::Pin => Some(&t3_ui::icons::PIN),
        SidebarDropVerb::Unpin => None,
        SidebarDropVerb::Settle => Some(&t3_ui::icons::CIRCLE_CHECK),
        SidebarDropVerb::Unsettle => Some(&t3_ui::icons::ROTATE_CCW),
        SidebarDropVerb::Wake => Some(&t3_ui::icons::ALARM_CLOCK),
    };
    if let Some(glyph) = glyph {
        badge = badge.child(rune::icon(glyph, 12.0).color(p.primary));
    }
    badge.child(text(label).font(type_scale::TWO_XS_MEDIUM).color(p.primary))
}

/// The card lifted under the pointer: where it floats and what it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub thread: ThreadId,
    pub left: f32,
    pub top: f32,
    pub width: f32,
}

/// The floating card's window position, from the dragged row's rect and the pointer's travel.
pub fn preview(state: &State) -> Option<Preview> {
    let State::Dragging {
        thread,
        start,
        pointer,
        rects,
        root,
        ..
    } = state
    else {
        return None;
    };
    let row_rect = rects.iter().find_map(|(item, rect)| match item {
        SidebarListItem::Thread { thread: id, .. } if id == thread => Some(*rect),
        _ => None,
    });
    let root = (*root)?;
    let (left, top, width, height) = match row_rect {
        Some(rect) => (
            rect[0] - root[0],
            rect[1] - root[1] + (pointer[1] - start[1]) - CARD_INSET,
            rect[2],
            rect[3] + CARD_INSET * 2.0,
        ),
        // Before the row's rect is measured: hang the card from the pointer, one card high.
        None => (
            8.0,
            pointer[1] - root[1] - 41.0,
            (root[2] - 16.0).max(0.0),
            CARD_HEIGHT,
        ),
    };
    // `restrictToFirstScrollableAncestor`: the card stops at the list viewport above the pinned
    // footer (`features/sidebar-chrome` is this region's `pt-1 pb-2` around a 32 pt row).
    let top = top.clamp(0.0, (root[3] - FOOTER_RESERVE - height).max(0.0));
    Some(Preview {
        thread: thread.clone(),
        left,
        top,
        width,
    })
}
