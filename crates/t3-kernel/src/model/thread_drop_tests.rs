//! Cases from upstream `apps/web/src/components/Sidebar.logic.test.ts` ("Working shelf" →
//! "dragging", including "reordering with cached offline configuration").

use super::*;
use crate::model::{sort_active_threads_by_order_key, sort_pinned_threads_by_order_key};
use SidebarSection::*;

fn id(s: &str) -> ThreadId {
    ThreadId(s.into())
}

fn ids(v: &[&str]) -> Vec<ThreadId> {
    v.iter().map(|s| id(s)).collect()
}

fn keys(v: &[(&str, Option<&str>)]) -> HashMap<ThreadId, Option<String>> {
    v.iter()
        .map(|(k, key)| (id(k), key.map(str::to_owned)))
        .collect()
}

fn row(key: &str, section: SidebarSection) -> SidebarListItem {
    SidebarListItem::Thread {
        thread: id(key),
        section,
    }
}

fn marker(m: SidebarListMarker) -> SidebarListItem {
    SidebarListItem::Marker(m)
}

fn items() -> Vec<SidebarListItem> {
    vec![
        marker(SidebarListMarker::PinnedHeader),
        row("p1", Pinned),
        marker(SidebarListMarker::PinnedDivider),
        row("a1", Active),
        row("a2", Active),
        marker(SidebarListMarker::WorkingHeader),
        row("w1", Working),
        marker(SidebarListMarker::SettledHeader),
        row("s1", Settled),
    ]
}

fn input<'a>(
    active: &'a ThreadId,
    active_section: SidebarSection,
    target: &'a SidebarDropTarget,
    pinned_order: &'a [ThreadId],
    pinned_keys: &'a HashMap<ThreadId, Option<String>>,
    active_order: &'a [ThreadId],
    active_keys: &'a HashMap<ThreadId, Option<String>>,
) -> ThreadDropInput<'a> {
    ThreadDropInput {
        active,
        active_section,
        active_pinned: active_section == Pinned,
        active_settled: active_section == Settled,
        supports_settlement: true,
        target,
        pinned_order,
        pinned_keys,
        reorderable: None,
        active_order,
        active_keys,
        active_reorderable: None,
        active_time_ordered: false,
    }
}

#[test]
fn never_drops_into_the_working_shelf_and_keeps_it_out_of_the_inbox_order() {
    let items = items();
    assert_eq!(resolve_sidebar_drop_target(&items, &id("a1"), &row("w1", Working)), None);
    assert_eq!(
        resolve_sidebar_drop_target(&items, &id("p1"), &row("a2", Active)),
        Some(SidebarDropTarget {
            section: Active,
            pinned_order: vec![],
            active_order: ids(&["a1", "a2", "p1"]),
        })
    );
    assert_eq!(resolve_sidebar_drop_verb(Active, Some(Working)), None);
}

#[test]
fn does_not_move_a_working_thread_when_its_reference_drag_ends_in_the_sidebar() {
    let items = items();
    for (section, over) in [(Pinned, "p1"), (Active, "a2"), (Settled, "s1")] {
        let over_item = items
            .iter()
            .find(|i| matches!(i, SidebarListItem::Thread { thread, .. } if thread.0 == over))
            .cloned()
            .expect("row");
        let target = resolve_sidebar_drop_target(&items, &id("w1"), &over_item).expect("target");
        assert_eq!(target.section, section);
        let pinned_keys = keys(&[("p1", Some("m"))]);
        let active_keys = keys(&[("a1", Some("f")), ("a2", Some("t"))]);
        let pinned = ids(&["p1"]);
        let active = ids(&["a1", "a2"]);
        let w1 = id("w1");
        let mut i = input(&w1, Working, &target, &pinned, &pinned_keys, &active, &active_keys);
        i.active_time_ordered = true;
        assert_eq!(plan_sidebar_thread_drop(&i), ThreadDropPlan::None);
    }
}

#[test]
fn arranges_the_rows_it_can_write_when_another_rows_server_cannot_store_an_order() {
    let a2 = id("a2");
    let target = SidebarDropTarget {
        section: Active,
        pinned_order: vec![],
        active_order: ids(&["offline", "a2", "a1"]),
    };
    let none = HashMap::new();
    let active_keys = keys(&[("offline", None), ("a1", None), ("a2", None)]);
    let order = ids(&["offline", "a1", "a2"]);
    let writable: HashSet<ThreadId> = ids(&["a1", "a2"]).into_iter().collect();
    let mut i = input(&a2, Active, &target, &[], &none, &order, &active_keys);
    i.active_reorderable = Some(&writable);
    let ThreadDropPlan::MoveActive { assignments, .. } = plan_sidebar_thread_drop(&i) else {
        panic!("expected move-active");
    };
    let written: Vec<&str> = assignments.iter().map(|a| a.thread.0.as_str()).collect();
    assert_eq!(written, ["a2", "a1"]);
    assert!(assignments[0].order_key < assignments[1].order_key);

    let target = SidebarDropTarget {
        section: Active,
        pinned_order: vec![],
        active_order: ids(&["a2", "offline"]),
    };
    let active_keys = keys(&[("offline", Some("m")), ("a2", Some("t"))]);
    let order = ids(&["offline", "a2"]);
    let writable: HashSet<ThreadId> = ids(&["a2"]).into_iter().collect();
    let mut i = input(&a2, Active, &target, &[], &none, &order, &active_keys);
    i.active_reorderable = Some(&writable);
    let ThreadDropPlan::MoveActive { assignments, .. } = plan_sidebar_thread_drop(&i) else {
        panic!("expected move-active");
    };
    assert!(assignments[0].order_key.as_str() < "m");
}

#[test]
fn only_changes_lifecycle_when_the_inbox_is_time_ordered() {
    let pinned_keys = keys(&[("p1", Some("m"))]);
    let active_keys = keys(&[("a1", Some("f")), ("a2", Some("t"))]);
    let pinned = ids(&["p1"]);
    let active = ids(&["a1", "a2"]);
    let a1 = id("a1");
    let target = SidebarDropTarget {
        section: Active,
        pinned_order: ids(&["p1"]),
        active_order: ids(&["a2", "a1"]),
    };
    let mut i = input(&a1, Active, &target, &pinned, &pinned_keys, &active, &active_keys);
    i.active_time_ordered = true;
    assert_eq!(plan_sidebar_thread_drop(&i), ThreadDropPlan::None);

    let p1 = id("p1");
    let target = SidebarDropTarget {
        section: Active,
        pinned_order: vec![],
        active_order: ids(&["a1", "p1", "a2"]),
    };
    let mut i = input(&p1, Pinned, &target, &pinned, &pinned_keys, &active, &active_keys);
    i.active_time_ordered = true;
    let plan = plan_sidebar_thread_drop(&i);
    assert_eq!(
        plan,
        ThreadDropPlan::MoveActive {
            order: None,
            assignments: vec![],
            unpin: true,
            unsettle: false,
            unsnooze: false,
        }
    );
    assert_eq!(plan.intents(&p1), [Intent::UnpinThread(p1.clone())]);
}

/// "reordering with cached offline configuration": `online` and `neighbor` are on a connected
/// server, `offline` is not, so only the first two are writable.
mod offline {
    use super::*;

    fn at(hour: i64) -> i64 {
        1_773_014_400_000 + hour * 3_600_000 // 2026-03-09T00:00Z
    }

    fn thread(name: &str, key: Option<&str>) -> Thread {
        let hour = match name {
            "offline" => 12,
            "online" => 11,
            _ => 10,
        };
        Thread {
            id: id(name),
            created_at_ms: at(hour),
            active_order_key: key.map(str::to_owned),
            pin_order_key: key.map(str::to_owned),
            ..Thread::default()
        }
    }

    struct Drop {
        plan: ThreadDropPlan,
        assignments: Vec<OrderAssignment>,
        actual: Vec<ThreadId>,
        target: Vec<ThreadId>,
    }

    fn plan_drop(section: SidebarSection, rows: &[Thread], moved: &Thread, order: &[&Thread], from: SidebarSection) -> Drop {
        let writable: HashSet<ThreadId> = rows
            .iter()
            .filter(|t| t.id.0 != "offline")
            .map(|t| t.id.clone())
            .collect();
        let sort = |rows: &[Thread]| -> Vec<ThreadId> {
            let refs: Vec<&Thread> = rows.iter().collect();
            let sorted = if section == Active {
                sort_active_threads_by_order_key(&refs)
            } else {
                sort_pinned_threads_by_order_key(&refs)
            };
            sorted.iter().map(|t| t.id.clone()).collect()
        };
        let original = sort(rows);
        let target_order: Vec<ThreadId> = order.iter().map(|t| t.id.clone()).collect();
        let keys: HashMap<ThreadId, Option<String>> = rows
            .iter()
            .map(|t| {
                let key = if section == Active {
                    Some(active_thread_sort_key(t))
                } else {
                    t.pin_order_key.clone()
                };
                (t.id.clone(), key)
            })
            .collect();
        let target = SidebarDropTarget {
            section,
            pinned_order: target_order.clone(),
            active_order: target_order.clone(),
        };
        let i = ThreadDropInput {
            active: &moved.id,
            active_section: from,
            active_pinned: from == Pinned,
            active_settled: false,
            supports_settlement: true,
            target: &target,
            pinned_order: &original,
            pinned_keys: &keys,
            reorderable: Some(&writable),
            active_order: &original,
            active_keys: &keys,
            active_reorderable: Some(&writable),
            active_time_ordered: false,
        };
        let plan = plan_sidebar_thread_drop(&i);
        let assignments = match &plan {
            ThreadDropPlan::MoveActive { assignments, .. }
            | ThreadDropPlan::ReorderPinned { assignments, .. } => assignments.clone(),
            ThreadDropPlan::Pin {
                order_key,
                extra_assignments,
                ..
            } => {
                let mut all = extra_assignments.clone();
                if let Some(order_key) = order_key {
                    all.push(OrderAssignment {
                        thread: moved.id.clone(),
                        order_key: order_key.clone(),
                    });
                }
                all
            }
            _ => vec![],
        };
        let written: HashMap<&ThreadId, &String> =
            assignments.iter().map(|a| (&a.thread, &a.order_key)).collect();
        let updated: Vec<Thread> = rows
            .iter()
            .map(|t| {
                let key = written.get(&t.id).map(|k| (*k).clone());
                Thread {
                    active_order_key: key.clone().or(t.active_order_key.clone()),
                    pin_order_key: key.or(t.pin_order_key.clone()),
                    ..t.clone()
                }
            })
            .collect();
        Drop {
            plan,
            assignments,
            actual: sort(&updated),
            target: target_order,
        }
    }

    #[test]
    fn preserves_a_keyed_offline_bound() {
        for section in [Active, Pinned] {
            let bound = thread("offline", Some("m"));
            let moved = thread("online", Some("t"));
            let rows = [bound.clone(), moved.clone()];
            let result = plan_drop(section, &rows, &moved, &[&moved, &bound], section);
            assert!(matches!(
                (section, &result.plan),
                (Active, ThreadDropPlan::MoveActive { .. }) | (Pinned, ThreadDropPlan::ReorderPinned { .. })
            ));
            let written: Vec<&ThreadId> = result.assignments.iter().map(|a| &a.thread).collect();
            assert_eq!(written, [&moved.id]);
            assert_eq!(result.actual, result.target);
        }
    }

    #[test]
    fn rejects_rebalancing_a_keyed_offline_bound_in_pinned() {
        let bound = thread("offline", Some("m"));
        let online = thread("online", None);
        let neighbor = thread("neighbor", None);
        let rows = [bound.clone(), online.clone(), neighbor.clone()];
        let result = plan_drop(Pinned, &rows, &online, &[&bound, &neighbor, &online], Pinned);
        assert_eq!(result.plan, ThreadDropPlan::None);
        assert!(result.assignments.is_empty());
    }

    #[test]
    fn rejects_crossing_the_frozen_keyless_boundary_in_pinned() {
        let bound = Thread {
            created_at_ms: at(10),
            ..thread("offline", None)
        };
        let online = thread("online", None);
        let rows = [bound.clone(), online.clone()];
        let result = plan_drop(Pinned, &rows, &online, &[&bound, &online], Pinned);
        assert_eq!(result.plan, ThreadDropPlan::None);
    }

    #[test]
    fn moves_a_thread_anywhere_around_an_offline_one_in_active() {
        for key in [None, Some("m")] {
            let offline = thread("offline", None);
            let neighbor = thread("neighbor", None);
            let moved = Thread {
                created_at_ms: at(9),
                ..thread("moved", key)
            };
            let rows = [offline.clone(), neighbor.clone(), moved.clone()];
            for order in [[&moved, &offline, &neighbor], [&offline, &moved, &neighbor]] {
                let result = plan_drop(Active, &rows, &moved, &order, Active);
                let written: Vec<&ThreadId> = result.assignments.iter().map(|a| &a.thread).collect();
                assert_eq!(written, [&moved.id]);
                assert_eq!(result.actual, result.target);
            }
        }
    }

    #[test]
    fn allows_realizable_moves_beside_a_frozen_keyless_row() {
        for section in [Active, Pinned] {
            let offline = thread("offline", None);
            let online = thread("online", None);
            let neighbor = thread("neighbor", None);
            let rows = [offline.clone(), online.clone(), neighbor.clone()];
            let order = if section == Active {
                [&offline, &neighbor, &online]
            } else {
                [&online, &neighbor, &offline]
            };
            let result = plan_drop(section, &rows, &online, &order, section);
            assert!(!result.assignments.is_empty());
            assert!(result.assignments.iter().all(|a| a.thread != offline.id));
            assert_eq!(result.actual, result.target);
        }
    }

    #[test]
    fn checks_fallback_assignments_to_other_rows_at_the_pinned_boundary() {
        let offline = thread("offline", None);
        let online = thread("online", None);
        let neighbor = thread("neighbor", None);
        let rows = [offline.clone(), online.clone(), neighbor.clone()];
        let result = plan_drop(Pinned, &rows, &online, &[&online, &offline, &neighbor], Pinned);
        assert_eq!(result.plan, ThreadDropPlan::None);
    }

    #[test]
    fn rejects_impossible_pin_placement_across_the_pinned_boundary() {
        let offline = thread("offline", None);
        let online = thread("online", None);
        let rows = [offline.clone(), online.clone()];
        let result = plan_drop(Pinned, &rows, &online, &[&offline, &online], Active);
        assert_eq!(result.plan, ThreadDropPlan::None);
    }

    #[test]
    fn unpins_a_thread_above_an_offline_one_in_active() {
        let offline = thread("offline", None);
        let online = thread("online", None);
        let rows = [offline.clone(), online.clone()];
        let result = plan_drop(Active, &rows, &online, &[&online, &offline], Pinned);
        let written: Vec<&ThreadId> = result.assignments.iter().map(|a| &a.thread).collect();
        assert_eq!(written, [&online.id]);
        assert_eq!(result.actual, result.target);
        let intents = result.plan.intents(&online.id);
        assert_eq!(intents[0], Intent::UnpinThread(online.id.clone()));
        assert!(matches!(intents[1], Intent::ReorderActiveThread { .. }));
    }
}
