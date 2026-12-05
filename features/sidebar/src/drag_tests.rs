//! [`crate::drag`]'s state machine tests.

use super::*;

use crate::drag_view::rows;
use crate::sections::Partition;

fn thread(id: &str) -> ThreadId {
    ThreadId(id.into())
}

fn item(id: &str, section: SidebarSection) -> SidebarListItem {
    SidebarListItem::Thread {
        thread: thread(id),
        section,
    }
}

fn marker(marker: SidebarListMarker) -> SidebarListItem {
    SidebarListItem::Marker(marker)
}

fn press(items: Vec<SidebarListItem>, rects: &[(SidebarListItem, Rect)]) -> State {
    let mut state = State::Idle;
    step(
        &mut state,
        Event::Down {
            thread: thread("b"),
            section: SidebarSection::Pinned,
            point: [40.0, 100.0],
            items: items.clone(),
        },
    );
    for item in items {
        step(
            &mut state,
            Event::Measured {
                item,
                rect: [0.0, 0.0, 200.0, 0.0],
            },
        );
    }
    for (item, rect) in rects {
        step(
            &mut state,
            Event::Measured {
                item: item.clone(),
                rect: *rect,
            },
        );
    }
    step(
        &mut state,
        Event::RootMeasured {
            rect: [0.0, 0.0, 260.0, 800.0],
        },
    );
    state
}

#[test]
fn a_press_stays_pressed_inside_the_activation_distance() {
    let mut state = State::default();
    step(
        &mut state,
        Event::Down {
            thread: thread("a"),
            section: SidebarSection::Pinned,
            point: [10.0, 10.0],
            items: vec![item("a", SidebarSection::Pinned)],
        },
    );
    assert!(matches!(state, State::Pressed { .. }));
    // Exactly 6 pt keeps dnd-kit's sensor pending (`Math.hypot <= distance`).
    step(
        &mut state,
        Event::Move {
            point: [13.0, 14.0],
        },
    );
    assert!(matches!(state, State::Pressed { .. }));
    let effects = step(
        &mut state,
        Event::Move {
            point: [20.0, 14.0],
        },
    );
    assert!(matches!(state, State::Dragging { .. }));
    assert_eq!(effects.into_iter().collect::<Vec<_>>(), [Effect::Begin]);
}

#[test]
fn a_released_press_is_a_click_not_a_drop() {
    let mut state = State::default();
    step(
        &mut state,
        Event::Down {
            thread: thread("a"),
            section: SidebarSection::Pinned,
            point: [10.0, 10.0],
            items: vec![item("a", SidebarSection::Pinned)],
        },
    );
    let effects = step(&mut state, Event::Up { cancelled: false });
    assert!(effects.is_empty());
    assert_eq!(state, State::Idle);
}

#[test]
fn over_is_the_nearest_resolvable_marker_or_row() {
    let pinned = marker(SidebarListMarker::PinnedHeader);
    let divider = marker(SidebarListMarker::PinnedDivider);
    let placeholder = marker(SidebarListMarker::ActivePlaceholder);
    let working = marker(SidebarListMarker::WorkingHeader);
    let items = vec![
        pinned.clone(),
        item("p1", SidebarSection::Pinned),
        item("p2", SidebarSection::Pinned),
        divider.clone(),
        placeholder.clone(),
        item("a1", SidebarSection::Active),
        item("a2", SidebarSection::Active),
        working.clone(),
    ];
    let rects = vec![
        (pinned.clone(), [0.0, 0.0, 200.0, 0.0]),
        (item("p1", SidebarSection::Pinned), [0.0, 0.0, 200.0, 82.0]),
        (item("p2", SidebarSection::Pinned), [0.0, 83.0, 200.0, 82.0]),
        (divider.clone(), [0.0, 166.0, 200.0, 0.0]),
        (placeholder.clone(), [0.0, 166.0, 200.0, 0.0]),
        (
            item("a1", SidebarSection::Active),
            [0.0, 166.0, 200.0, 82.0],
        ),
        (
            item("a2", SidebarSection::Active),
            [0.0, 248.0, 200.0, 82.0],
        ),
        (working.clone(), [0.0, 500.0, 200.0, 32.0]),
    ];
    // Above the first card.
    assert_eq!(over_at(&items, &rects, &thread("p1"), -50.0), Some(pinned));
    // Inside a card.
    assert_eq!(
        over_at(&items, &rects, &thread("p1"), 40.0),
        Some(item("p1", SidebarSection::Pinned))
    );
    // The divider's boundary wins over the first Active row's centre.
    let divider_at_166 = over_at(&items, &rects, &thread("p1"), 166.0);
    assert!(
        divider_at_166 == Some(divider) || divider_at_166 == Some(placeholder),
        "a boundary marker is the target at its line: {divider_at_166:?}"
    );
    // A Working header is not a drop target; the nearest Active row is.
    assert_eq!(
        over_at(&items, &rects, &thread("p1"), 510.0),
        Some(item("a2", SidebarSection::Active))
    );
}

#[test]
fn escape_cancels_without_a_drop() {
    let items = vec![
        marker(SidebarListMarker::PinnedHeader),
        item("a", SidebarSection::Pinned),
        marker(SidebarListMarker::PinnedDivider),
    ];
    let rects = vec![(item("a", SidebarSection::Pinned), [0.0, 0.0, 200.0, 82.0])];
    let mut state = press(items, &rects);
    step(
        &mut state,
        Event::Move {
            point: [40.0, 200.0],
        },
    );
    assert!(matches!(state, State::Dragging { .. }));
    let effects = step(&mut state, Event::Up { cancelled: true });
    assert!(effects.is_empty());
    assert_eq!(state, State::Cancelled);
    step(&mut state, Event::Finish);
    assert_eq!(state, State::Idle);
}

#[test]
fn a_drop_carries_the_row_it_was_over() {
    let pinned = marker(SidebarListMarker::PinnedHeader);
    let divider = marker(SidebarListMarker::PinnedDivider);
    let items = vec![
        pinned.clone(),
        item("a", SidebarSection::Pinned),
        item("b", SidebarSection::Pinned),
        divider.clone(),
    ];
    let rects = vec![
        (pinned, [0.0, 0.0, 200.0, 0.0]),
        (item("a", SidebarSection::Pinned), [0.0, 0.0, 200.0, 82.0]),
        (item("b", SidebarSection::Pinned), [0.0, 83.0, 200.0, 82.0]),
        (divider.clone(), [0.0, 166.0, 200.0, 0.0]),
    ];
    let mut state = press(items, &rects);
    // Drag "b" above "a": over the first row.
    step(
        &mut state,
        Event::Move {
            point: [40.0, 40.0],
        },
    );
    let effects = step(&mut state, Event::Up { cancelled: false });
    assert_eq!(
        effects.into_iter().collect::<Vec<_>>(),
        [Effect::Drop {
            thread: thread("b"),
            section: SidebarSection::Pinned,
            over: item("a", SidebarSection::Pinned),
        }]
    );
    assert!(matches!(state, State::Dropped { .. }));
    step(&mut state, Event::Finish);
    assert_eq!(state, State::Idle);
}

#[test]
fn finish_only_leaves_a_finished_drag() {
    let mut state = State::default();
    step(&mut state, Event::Finish);
    assert_eq!(state, State::Idle);
    let mut state = State::Pressed {
        thread: thread("a"),
        section: SidebarSection::Pinned,
        start: [0.0, 0.0],
        items: vec![],
        rects: vec![],
        root: None,
        cards: None,
    };
    step(&mut state, Event::Finish);
    assert!(matches!(state, State::Pressed { .. }));
}

#[test]
fn the_marker_lines_come_from_the_first_row_of_each_section() {
    let items = vec![
        marker(SidebarListMarker::PinnedHeader),
        item("p1", SidebarSection::Pinned),
        item("p2", SidebarSection::Pinned),
        marker(SidebarListMarker::PinnedDivider),
        marker(SidebarListMarker::ActivePlaceholder),
        item("a1", SidebarSection::Active),
    ];
    let rects = vec![
        (
            item("p1", SidebarSection::Pinned),
            [0.0, 102.0, 200.0, 78.0],
        ),
        (
            item("p2", SidebarSection::Pinned),
            [0.0, 185.0, 200.0, 78.0],
        ),
        (
            item("a1", SidebarSection::Active),
            [0.0, 434.0, 200.0, 78.0],
        ),
    ];
    let lines = with_markers(&items, &rects);
    let at = |m: SidebarListMarker| {
        lines
            .iter()
            .find(|(item, _)| item == &marker(m))
            .map(|(_, rect)| rect[1])
    };
    // A 16 pt "Pinned" label starts at the first card's wrapper top (102 - 2).
    assert_eq!(at(SidebarListMarker::PinnedHeader), Some(108.0));
    // The "Active" label's centre sits 14 pt above the first Active card's wrapper top.
    assert_eq!(at(SidebarListMarker::PinnedDivider), Some(418.0));
    assert_eq!(at(SidebarListMarker::ActivePlaceholder), Some(418.0));
    // Dropping at the header line targets Pinned; at the Active line targets Active.
    assert_eq!(
        over_at(&items, &rects, &thread("p2"), 108.0),
        Some(marker(SidebarListMarker::PinnedHeader))
    );
    assert_eq!(
        over_at(&items, &rects, &thread("p1"), 418.0),
        Some(marker(SidebarListMarker::PinnedDivider))
            .or(Some(marker(SidebarListMarker::ActivePlaceholder)))
    );
}

#[test]
fn rows_keep_the_carried_card_mounted_in_its_slot() {
    let threads = vec![
        Thread {
            id: thread("one"),
            pinned_at_ms: Some(1),
            ..Thread::default()
        },
        Thread {
            id: thread("two"),
            pinned_at_ms: Some(1),
            ..Thread::default()
        },
    ];
    let pinned: Vec<&Thread> = threads.iter().collect();
    let part = Partition {
        pinned,
        ..Partition::default()
    };
    let idle = rows(&part, &State::Idle);
    assert_eq!(idle.len(), 2);
    assert!(!idle.iter().any(|row| row.carried));

    let dragging = State::Dragging {
        thread: threads[1].id.clone(),
        section: SidebarSection::Pinned,
        start: [0.0, 0.0],
        pointer: [0.0, 20.0],
        items: vec![],
        rects: vec![],
        root: None,
        cards: None,
        over: None,
    };
    let carried = rows(&part, &dragging);
    assert_eq!(carried.len(), 2, "the carried card keeps its slot");
    assert!(!carried[0].carried);
    assert!(carried[1].carried);
}
