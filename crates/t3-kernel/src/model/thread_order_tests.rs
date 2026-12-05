//! Cases from upstream `packages/client-runtime/src/state/threadSort.test.ts` and
//! `apps/web/src/components/Sidebar.logic.test.ts` (`pinOrderKeyBetween`,
//! `sortPinnedThreadsForSidebar`).

use super::*;

fn id(s: &str) -> ThreadId {
    ThreadId(s.into())
}

fn ids(threads: &[&Thread]) -> Vec<String> {
    threads.iter().map(|t| t.id.0.clone()).collect()
}

/// `Date.parse` of the `2026-03-DDTHH:00:00.000Z` stamps the cases use.
fn at(day: i64, hour: i64) -> i64 {
    const MARCH_1_2026: i64 = 1_772_323_200_000;
    MARCH_1_2026 + (day - 1) * 86_400_000 + hour * 3_600_000
}

fn thread(name: &str, created_at_ms: i64) -> Thread {
    Thread {
        id: id(name),
        created_at_ms,
        ..Thread::default()
    }
}

#[test]
fn stays_strictly_ordered_under_repeated_top_insertion() {
    let mut head: Option<String> = None;
    let mut keys = HashSet::new();
    for _ in 0..100 {
        let key = pin_order_key_between(None, head.as_deref()).expect("key");
        if let Some(head) = &head {
            assert!(key < *head);
        }
        keys.insert(key.clone());
        head = Some(key);
    }
    assert_eq!(keys.len(), 100);
}

#[test]
fn stays_strictly_ordered_under_repeated_middle_insertion() {
    let mut low = pin_order_key_between(None, None).expect("low");
    let mut high = pin_order_key_between(Some(&low), None).expect("high");
    for i in 0..100 {
        let key = pin_order_key_between(Some(&low), Some(&high)).expect("key");
        assert!(low < key && key < high, "{low} < {key} < {high}");
        if i % 2 == 0 {
            low = key;
        } else {
            high = key;
        }
    }
}

#[test]
fn returns_none_for_corrupt_or_out_of_order_bounds() {
    assert_eq!(pin_order_key_between(Some("z"), Some("a")), None);
    assert_eq!(pin_order_key_between(Some("A!"), None), None);
    assert_eq!(pin_order_key_between(None, Some("ma")), None);
    assert_eq!(pin_order_key_between(Some("m"), Some("m")), None);
}

#[test]
fn keeps_hidden_slots_available_when_inserting_between_visible_neighbors() {
    let midpoint = pin_order_key_between(Some("f"), Some("t")).expect("midpoint");
    let keys = HashMap::from([
        (id("a"), Some("f".to_owned())),
        (id("b"), Some("t".to_owned())),
        (id("moved"), Some("z".to_owned())),
        (id("snoozed"), Some(midpoint.clone())),
    ]);
    let assignments = plan_pinned_reorder(&[id("a"), id("moved"), id("b")], &keys, &id("moved"));
    assert_eq!(assignments.len(), 1);
    let key = &assignments[0].order_key;
    assert!(key.as_str() > "f" && key.as_str() < "t");
    assert_ne!(*key, midpoint);
    assert_eq!(assignments[0].thread, id("moved"));
}

#[test]
fn materializes_keyless_rows_without_overwriting_hidden_slots() {
    let reserved = generate_spread_pin_order_keys(6);
    let mut keys: HashMap<ThreadId, Option<String>> =
        HashMap::from([(id("a"), None), (id("b"), None), (id("c"), None)]);
    for (i, key) in reserved.iter().enumerate() {
        keys.insert(id(&format!("hidden-{i}")), Some(key.clone()));
    }
    let assignments = plan_pinned_reorder(&[id("c"), id("a"), id("b")], &keys, &id("c"));
    let order: Vec<&str> = assignments.iter().map(|a| a.thread.0.as_str()).collect();
    assert_eq!(order, ["c", "a", "b"]);
    let written: Vec<&String> = assignments.iter().map(|a| &a.order_key).collect();
    let mut sorted = written.clone();
    sorted.sort();
    assert_eq!(written, sorted);
    assert_eq!(written.iter().collect::<HashSet<_>>().len(), 3);
    assert!(written.iter().all(|key| !reserved.contains(key)));
}

#[test]
fn spread_keys_are_unique_and_insertable() {
    for count in [0, 1, 650, 675, 676, 1_001, 2_000] {
        let keys = generate_spread_pin_order_keys(count);
        assert_eq!(keys.len(), count);
        assert_eq!(keys.iter().collect::<HashSet<_>>().len(), count);
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(sorted, keys, "{count} keys sort as generated");
        for (index, after) in keys.iter().enumerate() {
            let before = index.checked_sub(1).map(|i| keys[i].as_str());
            assert!(after.bytes().all(|c| c.is_ascii_lowercase()) && !after.ends_with('a'));
            let between = pin_order_key_between(before, Some(after)).expect("room before");
            assert!(between < *after);
            if let Some(before) = before {
                assert!(between.as_str() > before);
            }
        }
    }
}

#[test]
fn sorts_keyed_pinned_threads_ahead_of_keyless_ones_in_creation_order() {
    let keyed = |name: &str, created: i64, key: &str| Thread {
        pin_order_key: Some(key.into()),
        ..thread(name, created)
    };
    let threads = [
        thread("keyless-old", at(9, 8)),
        keyed("second", at(9, 9), "t"),
        thread("keyless-new", at(9, 12)),
        keyed("first", at(9, 7), "g"),
    ];
    let refs: Vec<&Thread> = threads.iter().collect();
    assert_eq!(
        ids(&sort_pinned_threads_by_order_key(&refs)),
        ["first", "second", "keyless-new", "keyless-old"]
    );
}

#[test]
fn breaks_equal_pin_keys_by_id() {
    let threads = [
        Thread {
            pin_order_key: Some("m".into()),
            ..thread("b", at(9, 10))
        },
        Thread {
            pin_order_key: Some("m".into()),
            ..thread("a", at(9, 11))
        },
    ];
    let refs: Vec<&Thread> = threads.iter().collect();
    assert_eq!(ids(&sort_pinned_threads_by_order_key(&refs)), ["a", "b"]);
}

#[test]
fn keeps_new_and_reopened_threads_ahead_of_the_saved_order() {
    let threads = [
        Thread {
            active_order_key: Some("f".into()),
            ..thread("arranged-first", at(9, 9))
        },
        thread("new", at(9, 11)),
        Thread {
            unsettled_at_ms: Some(at(9, 13)),
            active_order_key: Some("t".into()),
            ..thread("arranged-last", at(9, 12))
        },
        Thread {
            unsettled_at_ms: Some(at(9, 12)),
            ..thread("reopened", at(1, 9))
        },
    ];
    let refs: Vec<&Thread> = threads.iter().collect();
    assert_eq!(
        ids(&sort_active_threads_by_order_key(&refs)),
        ["reopened", "new", "arranged-first", "arranged-last"]
    );
}

#[test]
fn places_an_arranged_thread_between_unarranged_ones_without_arranging_them() {
    let newer = thread("newer", at(9, 12));
    let older = thread("older", at(9, 10));
    let arranged = Thread {
        active_order_key: pin_order_key_between(
            Some(&active_thread_sort_key(&newer)),
            Some(&active_thread_sort_key(&older)),
        ),
        ..thread("arranged", at(1, 9))
    };
    assert!(arranged.active_order_key.is_some());
    let brand_new = thread("brand-new", at(10, 9));
    let saved = Thread {
        active_order_key: Some("b".into()),
        ..thread("saved", at(11, 9))
    };
    let threads = [saved, older, arranged, newer, brand_new];
    let refs: Vec<&Thread> = threads.iter().collect();
    assert_eq!(
        ids(&sort_active_threads_by_order_key(&refs)),
        ["brand-new", "newer", "arranged", "older", "saved"]
    );
}

#[test]
fn breaks_equal_active_keys_by_thread_then_environment() {
    for key in [None, Some("m".to_owned())] {
        let threads: Vec<Thread> = [("thread-b", "env-a"), ("thread-a", "env-b"), ("thread-a", "env-a")]
            .into_iter()
            .map(|(name, env)| Thread {
                environment_id: env.into(),
                active_order_key: key.clone(),
                ..thread(name, at(9, 10))
            })
            .collect();
        let refs: Vec<&Thread> = threads.iter().collect();
        let sorted: Vec<String> = sort_active_threads_by_order_key(&refs)
            .iter()
            .map(|t| format!("{}:{}", t.id.0, t.environment_id))
            .collect();
        assert_eq!(sorted, ["thread-a:env-a", "thread-a:env-b", "thread-b:env-a"]);
    }
}

#[test]
fn materializes_a_large_active_list_without_changing_the_requested_order() {
    let threads: Vec<Thread> = (0..1_200)
        .map(|i| thread(&i.to_string(), at(9, 10)))
        .collect();
    let ordered: Vec<ThreadId> = threads.iter().rev().map(|t| t.id.clone()).collect();
    let keys: HashMap<ThreadId, Option<String>> = threads
        .iter()
        .map(|t| (t.id.clone(), t.active_order_key.clone()))
        .collect();
    let assignments = plan_pinned_reorder(&ordered, &keys, &ordered[0]);
    let written: HashMap<&ThreadId, &String> =
        assignments.iter().map(|a| (&a.thread, &a.order_key)).collect();
    let updated: Vec<Thread> = threads
        .iter()
        .map(|t| Thread {
            active_order_key: written.get(&t.id).map(|k| (*k).clone()),
            ..t.clone()
        })
        .collect();
    let refs: Vec<&Thread> = updated.iter().collect();
    let sorted: Vec<ThreadId> = sort_active_threads_by_order_key(&refs)
        .iter()
        .map(|t| t.id.clone())
        .collect();
    assert_eq!(sorted, ordered);
}
