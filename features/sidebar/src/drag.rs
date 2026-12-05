//! Dragging a Pinned or Active card to a new place in the sidebar: the press-to-drag threshold,
//! the floating card and its drop marker, and the intents a drop sends. Upstream
//! `apps/web/src/components/Sidebar.tsx` (`DndContext`, `onDragStart`/`onDragOver`/`onDragEnd`,
//! `handleThreadDragEnd`), `sidebar/SidebarThreadRow.tsx` (`useSortable`, the lifted card, the
//! drop-verb badge) and `sidebar/SidebarListMarkers.tsx` (the Pinned/Active boundary labels and
//! section placeholders), at `UPSTREAM`. `Sidebar.pointer.ts` supplies the 6 pt activation
//! distance and Escape cancellation; `Sidebar.drag.ts` the projected list. The drop itself is
//! `t3_kernel`'s `plan_sidebar_thread_drop`.
//!
//! One `State` machine carries the gesture (idle → pressed → dragging → dropped/cancelled);
//! [`step`] is the only transition. Geometry is measured through [`Tx::read_layout`] when the
//! press lands, the same rects dnd-kit reads for collision detection.

use crate::SidebarState;
use crate::sections::list_items;
use rune::machine::Effects;
use rune::{Drag, Phase, Tx};
use t3_kernel::{
    AppState, SidebarDropTarget, SidebarDropVerb, SidebarListItem, SidebarListMarker,
    SidebarSection, Thread, ThreadDropInput, ThreadDropPlan, ThreadId, plan_sidebar_thread_drop,
    resolve_sidebar_drop_target, resolve_sidebar_drop_verb, sidebar_order_keys,
};

/// `SIDEBAR_DRAG_DISTANCE`: dnd-kit's pointer sensor starts a drag once the pointer has
/// travelled this far (Euclidean) from the press.
pub const ACTIVATION_DISTANCE: f32 = 6.0;
/// A section placeholder's hint (`h-9`).
pub const PLACEHOLDER_HEIGHT: f32 = 36.0;
/// The card wrapper's vertical padding (`py-0.5`), between the row slot and the card surface.
pub const CARD_INSET: f32 = 2.0;
/// A card's slot height (`sidebarCardHeightRem` at the default layout, plus `py-0.5`): the
/// virtual list's estimate, and the height of the carried card's empty landing slot.
pub const CARD_HEIGHT: f32 = 82.0;
/// The sidebar footer reserve (`features/sidebar-chrome`, `pt-1 pb-2` around a 32 pt row), so a
/// carried card stops where the list viewport does.
pub(crate) const FOOTER_RESERVE: f32 = 44.0;
/// Where the "Pinned" label's centre sits below the first card's wrapper top (a 16 pt label at
/// the top of the section).
pub(crate) const PINNED_LABEL_OFFSET: f32 = 8.0;
/// Where the "Active" label's centre sits above the first Active card's wrapper top.
pub(crate) const ACTIVE_LABEL_OFFSET: f32 = 14.0;

/// A measured row or marker, in window points.
pub type Rect = [f32; 4];

/// The drag gesture's state. Each variant holds only what it needs.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    /// The pointer went down on a card and has not travelled [`ACTIVATION_DISTANCE`] yet.
    Pressed {
        thread: ThreadId,
        section: SidebarSection,
        start: [f32; 2],
        items: Vec<SidebarListItem>,
        rects: Vec<(SidebarListItem, Rect)>,
        root: Option<Rect>,
        cards: Option<Rect>,
    },
    /// The press became a drag. `over` is the item under the pointer's last position.
    Dragging {
        thread: ThreadId,
        section: SidebarSection,
        start: [f32; 2],
        pointer: [f32; 2],
        items: Vec<SidebarListItem>,
        rects: Vec<(SidebarListItem, Rect)>,
        root: Option<Rect>,
        cards: Option<Rect>,
        over: Option<SidebarListItem>,
    },
    /// Released over `over`; [`Effect::Drop`] carries it to the app.
    Dropped {
        thread: ThreadId,
        section: SidebarSection,
        over: SidebarListItem,
    },
    /// Escape (or a lost pointer) ended the drag; nothing is sent.
    Cancelled,
}

/// What the machine hears. Geometry arrives as separate measurements so [`step`] stays pure.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Down {
        thread: ThreadId,
        section: SidebarSection,
        point: [f32; 2],
        items: Vec<SidebarListItem>,
    },
    Measured {
        item: SidebarListItem,
        rect: Rect,
    },
    RootMeasured {
        rect: Rect,
    },
    CardsMeasured {
        rect: Rect,
    },
    Move {
        point: [f32; 2],
    },
    Up {
        cancelled: bool,
    },
    /// Ends a `Dropped`/`Cancelled` state after its effects ran.
    Finish,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// The press became a drag: close any hover controls or row menu.
    Begin,
    Drop {
        thread: ThreadId,
        section: SidebarSection,
        over: SidebarListItem,
    },
}

impl State {
    pub fn is_gesture(&self) -> bool {
        matches!(self, State::Pressed { .. } | State::Dragging { .. })
    }

    pub fn is_dragging(&self) -> bool {
        matches!(self, State::Dragging { .. })
    }

    /// The thread this gesture carries, if any.
    pub fn thread(&self) -> Option<&ThreadId> {
        match self {
            State::Pressed { thread, .. }
            | State::Dragging { thread, .. }
            | State::Dropped { thread, .. } => Some(thread),
            State::Idle | State::Cancelled => None,
        }
    }
}

/// The one transition.
pub fn step(state: &mut State, event: Event) -> Effects<Effect> {
    match event {
        Event::Down {
            thread,
            section,
            point,
            items,
        } => {
            *state = State::Pressed {
                thread,
                section,
                start: point,
                items,
                rects: Vec::new(),
                root: None,
                cards: None,
            };
            Effects::none()
        }
        Event::Measured { item, rect } => {
            if let State::Pressed { rects, .. } | State::Dragging { rects, .. } = state {
                if let Some(slot) = rects.iter_mut().find(|(known, _)| *known == item) {
                    slot.1 = rect;
                } else {
                    rects.push((item, rect));
                }
            }
            Effects::none()
        }
        Event::RootMeasured { rect } => {
            if let State::Pressed { root, .. } | State::Dragging { root, .. } = state {
                *root = Some(rect);
            }
            Effects::none()
        }
        Event::CardsMeasured { rect } => {
            if let State::Pressed { cards, .. } | State::Dragging { cards, .. } = state {
                *cards = Some(rect);
            }
            Effects::none()
        }
        Event::Move { point } => match state {
            State::Pressed {
                thread,
                section,
                start,
                items,
                rects,
                root,
                cards,
            } => {
                let dx = point[0] - start[0];
                let dy = point[1] - start[1];
                if dx.hypot(dy) <= ACTIVATION_DISTANCE {
                    return Effects::none();
                }
                let over = over_at(items, rects, thread, point[1]);
                *state = State::Dragging {
                    thread: thread.clone(),
                    section: *section,
                    start: *start,
                    pointer: point,
                    items: std::mem::take(items),
                    rects: std::mem::take(rects),
                    root: *root,
                    cards: *cards,
                    over,
                };
                Effects::one(Effect::Begin)
            }
            State::Dragging {
                thread,
                items,
                rects,
                pointer,
                over,
                ..
            } => {
                *pointer = point;
                *over = over_at(items, rects, thread, point[1]);
                Effects::none()
            }
            _ => Effects::none(),
        },
        Event::Up { cancelled } => match state {
            State::Dragging {
                thread,
                section,
                over: Some(over),
                ..
            } if !cancelled => {
                let (thread, section, over) = (thread.clone(), *section, over.clone());
                *state = State::Dropped {
                    thread: thread.clone(),
                    section,
                    over: over.clone(),
                };
                Effects::one(Effect::Drop {
                    thread,
                    section,
                    over,
                })
            }
            State::Dragging { .. } => {
                *state = State::Cancelled;
                Effects::none()
            }
            // A press released before it became a drag is a click, which `on_press` handles.
            State::Pressed { .. } => {
                *state = State::Idle;
                Effects::none()
            }
            _ => Effects::none(),
        },
        Event::Finish => {
            if matches!(state, State::Dropped { .. } | State::Cancelled) {
                *state = State::Idle;
            }
            Effects::none()
        }
    }
}

/// The row under the pointer: nearest measured item centre, skipping targets upstream's
/// collision detection rejects (the Working and Snoozed markers). A zero-height marker at a
/// boundary wins ties against the rows around it, as dnd-kit's `closestCenter` does.
///
/// The Pinned and Active markers are overlays, so they have no measured rects; their positions
/// are derived from the first row of each section, exactly where
/// [`crate::drag_view::markers`] draws them.
fn over_at(
    items: &[SidebarListItem],
    rects: &[(SidebarListItem, Rect)],
    active: &ThreadId,
    y: f32,
) -> Option<SidebarListItem> {
    let rects = with_markers(items, rects);
    let mut candidates: Vec<(&SidebarListItem, f32)> = rects
        .iter()
        .map(|(item, rect)| (item, (rect[1] + rect[3] / 2.0 - y).abs()))
        .collect();
    candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
    candidates
        .into_iter()
        .find(|(item, _)| resolve_sidebar_drop_target(items, active, item).is_some())
        .map(|(item, _)| item.clone())
}

/// The measured rects plus the overlay markers' inferred lines.
fn with_markers(
    items: &[SidebarListItem],
    rects: &[(SidebarListItem, Rect)],
) -> Vec<(SidebarListItem, Rect)> {
    let thread_rect = |section: SidebarSection, last: bool| -> Option<Rect> {
        let found = rects.iter().filter_map(|(item, rect)| match item {
            SidebarListItem::Thread { section: at, .. } if *at == section => Some(*rect),
            _ => None,
        });
        if last {
            found.fold(None, |acc: Option<Rect>, rect| match acc {
                Some(old) if old[1] > rect[1] => Some(old),
                _ => Some(rect),
            })
        } else {
            found.min_by(|a, b| a[1].total_cmp(&b[1]))
        }
    };
    let pinned_top = thread_rect(SidebarSection::Pinned, false);
    let active_top = thread_rect(SidebarSection::Active, false);
    let pinned_bottom = thread_rect(SidebarSection::Pinned, true);
    let first_top = pinned_top.or(active_top);
    let pinned_line = first_top.map(|rect| {
        [
            rect[0],
            rect[1] - CARD_INSET + PINNED_LABEL_OFFSET,
            rect[2],
            0.0,
        ]
    });
    let active_line = active_top
        .map(|rect| {
            [
                rect[0],
                rect[1] - CARD_INSET - ACTIVE_LABEL_OFFSET,
                rect[2],
                0.0,
            ]
        })
        .or_else(|| {
            pinned_bottom.map(|rect| {
                [
                    rect[0],
                    rect[1] + rect[3] + CARD_INSET - ACTIVE_LABEL_OFFSET,
                    rect[2],
                    0.0,
                ]
            })
        });
    let mut out = rects.to_vec();
    let mut add = |marker: SidebarListMarker, rect: Option<Rect>| {
        let item = SidebarListItem::Marker(marker);
        if items.contains(&item) && !out.iter().any(|(known, _)| known == &item) {
            if let Some(rect) = rect {
                out.push((item, rect));
            }
        }
    };
    add(SidebarListMarker::PinnedHeader, pinned_line);
    add(SidebarListMarker::PinnedDivider, active_line);
    add(SidebarListMarker::ActivePlaceholder, active_line);
    out
}

/// What the current drag resolves to: the drop target and the verb its card shows.
#[derive(Clone, Debug, Default)]
pub struct Resolved {
    pub target: Option<SidebarDropTarget>,
    pub verb: Option<SidebarDropVerb>,
}

/// Resolves a dragging state: which item the pointer is over and the badge its card shows.
pub fn resolve(s: &AppState, state: &State) -> Resolved {
    let State::Dragging {
        thread,
        section,
        over,
        ..
    } = state
    else {
        return Resolved::default();
    };
    let Some(over) = over.as_ref() else {
        return Resolved::default();
    };
    let items = list_items(s);
    let Some(target) = resolve_sidebar_drop_target(&items, thread, over) else {
        return Resolved::default();
    };
    let verb = resolve_sidebar_drop_verb(*section, Some(target.section));
    Resolved {
        target: Some(target),
        verb,
    }
}

/// `planSidebarThreadDrop` for a target resolved from the live model.
pub fn plan_for(
    s: &AppState,
    thread: &ThreadId,
    section: SidebarSection,
    target: &SidebarDropTarget,
) -> ThreadDropPlan {
    let part = crate::sections::partition(&s.model.threads, s.model.now_ms);
    let pinned_order: Vec<ThreadId> = part.pinned.iter().map(|t| t.id.clone()).collect();
    let active: Vec<&Thread> = part.active.clone();
    let active_order: Vec<ThreadId> = active.iter().map(|t| t.id.clone()).collect();
    let (pinned_keys, active_keys) = sidebar_order_keys(&s.model.threads, &active);
    let record = s.model.thread(thread);
    let input = ThreadDropInput {
        active: thread,
        active_section: section,
        active_pinned: record.is_some_and(|t| t.pinned_at_ms.is_some()),
        active_settled: record.is_some_and(|t| t.settled),
        supports_settlement: true,
        target,
        pinned_order: &pinned_order,
        pinned_keys: &pinned_keys,
        reorderable: None,
        active_order: &active_order,
        active_keys: &active_keys,
        active_reorderable: None,
        active_time_ordered: true,
    };
    plan_sidebar_thread_drop(&input)
}

/// The kernel's section for one of the sidebar's drawing sections.
pub fn kernel_section(section: crate::sections::Section) -> SidebarSection {
    match section {
        crate::sections::Section::Pinned => SidebarSection::Pinned,
        crate::sections::Section::Active => SidebarSection::Active,
        crate::sections::Section::Working => SidebarSection::Working,
        crate::sections::Section::Snoozed => SidebarSection::Snoozed,
        crate::sections::Section::Settled => SidebarSection::Settled,
    }
}

/// The pointer moved over a card: step the machine, queueing the layout reads the first press
/// needs and carrying the effects out.
pub fn pointer(
    s: &mut AppState,
    tx: &mut Tx,
    thread: &ThreadId,
    section: SidebarSection,
    d: &Drag,
) {
    match d.phase {
        Phase::Down => down(s, tx, thread, section, d.window_point()),
        Phase::Move => move_to(s, d.window_point()),
        Phase::Up => up(s, d.cancelled()),
    }
}

fn down(
    s: &mut AppState,
    tx: &mut Tx,
    thread: &ThreadId,
    section: SidebarSection,
    point: [f32; 2],
) {
    // dnd-kit disables a row's sortable while its title editor is open (`sortableDisabled`).
    if crate::actions::rename_active(s, thread) {
        return;
    }
    let items = list_items(s);
    {
        let st = s.slots.get_mut::<SidebarState>();
        let _ = step(
            &mut st.drag,
            Event::Down {
                thread: thread.clone(),
                section,
                point,
                items: items.clone(),
            },
        );
    }
    tx.read_layout("sidebar", |s: &mut AppState, rect, _| {
        if let Some(rect) = rect {
            measured_root(s, rect);
        }
    });
    tx.read_layout("sidebar/cards", |s: &mut AppState, rect, _| {
        if let Some(rect) = rect {
            measured_cards(s, rect);
        }
    });
    for item in items {
        let key = item_key(&item);
        let callback_item = item.clone();
        tx.read_layout(key, move |s: &mut AppState, rect, _| {
            if let Some(rect) = rect {
                measured(s, callback_item.clone(), rect);
            }
        });
    }
}

fn measured(s: &mut AppState, item: SidebarListItem, rect: Rect) {
    let st = s.slots.get_mut::<SidebarState>();
    if st.drag.is_gesture() {
        let _ = step(&mut st.drag, Event::Measured { item, rect });
    }
}

fn measured_root(s: &mut AppState, rect: Rect) {
    let st = s.slots.get_mut::<SidebarState>();
    if st.drag.is_gesture() {
        let _ = step(&mut st.drag, Event::RootMeasured { rect });
    }
}

fn measured_cards(s: &mut AppState, rect: Rect) {
    let st = s.slots.get_mut::<SidebarState>();
    if st.drag.is_gesture() {
        let _ = step(&mut st.drag, Event::CardsMeasured { rect });
    }
}

fn move_to(s: &mut AppState, point: [f32; 2]) {
    let st = s.slots.get_mut::<SidebarState>();
    let effects = step(&mut st.drag, Event::Move { point });
    apply(s, effects);
}

fn up(s: &mut AppState, cancelled: bool) {
    let st = s.slots.get_mut::<SidebarState>();
    let effects = step(&mut st.drag, Event::Up { cancelled });
    apply(s, effects);
    let st = s.slots.get_mut::<SidebarState>();
    let _ = step(&mut st.drag, Event::Finish);
}

fn apply(s: &mut AppState, effects: Effects<Effect>) {
    for effect in effects {
        match effect {
            Effect::Begin => {
                // Hover controls and a row's menu close when the card lifts off.
                s.slots.get_mut::<SidebarState>().actions = crate::actions::State::Idle;
            }
            Effect::Drop {
                thread,
                section,
                over,
            } => drop_now(s, &thread, section, &over),
        }
    }
}

/// `handleThreadDragEnd`: push the plan's intents in upstream's order.
fn drop_now(s: &mut AppState, thread: &ThreadId, section: SidebarSection, over: &SidebarListItem) {
    let items = list_items(s);
    let Some(target) = resolve_sidebar_drop_target(&items, thread, over) else {
        return;
    };
    let plan = plan_for(s, thread, section, &target);
    for intent in plan.intents(thread) {
        s.send(intent);
    }
}

/// The element key a list item was drawn with (see `Sidebar.tsx`'s `sidebarListItemId` and the
/// marker keys in [`crate::shelf`]).
fn item_key(item: &SidebarListItem) -> String {
    match item {
        SidebarListItem::Thread { thread, .. } => format!("sidebar/thread/{}", thread.0),
        SidebarListItem::Marker(marker) => marker_key(*marker).into(),
    }
}

fn marker_key(marker: SidebarListMarker) -> &'static str {
    match marker {
        SidebarListMarker::PinnedHeader => "sidebar/marker/pinned-header",
        SidebarListMarker::PinnedDivider => "sidebar/marker/pinned-divider",
        SidebarListMarker::ActivePlaceholder => "sidebar/marker/active-placeholder",
        SidebarListMarker::SettledPlaceholder => "sidebar/marker/settled-placeholder",
        SidebarListMarker::WorkingHeader => "sidebar/shelf/working",
        SidebarListMarker::SnoozedHeader => "sidebar/shelf/snoozed",
        SidebarListMarker::SettledHeader => "sidebar/shelf/settled",
    }
}

#[cfg(test)]
#[path = "drag_tests.rs"]
mod tests;
