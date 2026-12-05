//! Order keys for the sidebar's Pinned and Active sections, and the sorts that read them.
//!
//! Upstream: `packages/shared/src/pinOrderKey.ts` (`pinOrderKeyBetween`,
//! `topOfPinnedRunOrderKey`, `generateSpreadPinOrderKeys`) and
//! `packages/client-runtime/src/state/threadSort.ts` (`planPinnedReorder`,
//! `sortPinnedThreadsByOrderKey`, `activeThreadSortKey`, `sortActiveThreadsByOrderKey`).
//!
//! Keys are lowercase digit strings (`a`–`z`) read as fractions and compared as plain strings; a
//! smaller key sorts higher. A key never ends in `a`, so there is always room before it. Keys
//! are ASCII, so byte order is upstream's string order. Upstream breaks ties with
//! `localeCompare` on ids; rt3c compares bytes, which agrees for the ASCII ids servers issue.

use std::collections::{HashMap, HashSet};

use super::{Thread, ThreadId};

const DIGITS: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const BASE: usize = 26;
/// Prefix of a tier that sorts before every plain key (`LEADING_ORDER_TIER`); see
/// [`active_thread_sort_key`].
pub const LEADING_ORDER_TIER: &str = "0";

fn digit(c: u8) -> Option<usize> {
    c.is_ascii_lowercase().then(|| usize::from(c - b'a'))
}

fn is_valid_order_key(key: &str) -> bool {
    let key = key.strip_prefix(LEADING_ORDER_TIER).unwrap_or(key);
    // A trailing minimum digit would leave no room before the key; generators never write it.
    !key.is_empty() && key.bytes().all(|c| digit(c).is_some()) && !key.ends_with('a')
}

/// `pinOrderMidpoint`: the midpoint of two digit strings read as fractions in (0, 1); `""`
/// stands for the open bound on either side. `None` where upstream throws (bounds out of order).
fn midpoint(a: &str, b: &str) -> Option<String> {
    if !b.is_empty() && a >= b {
        return None;
    }
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    if !b.is_empty() {
        let mut n = 0;
        while n < bb.len() && ab.get(n).copied().unwrap_or(b'a') == bb[n] {
            n += 1;
        }
        if n > 0 {
            let rest = midpoint(a.get(n..).unwrap_or(""), &b[n..])?;
            return Some(format!("{}{rest}", &b[..n]));
        }
    }
    let digit_a = ab.first().map_or(Some(0), |&c| digit(c))?;
    let digit_b = bb.first().map_or(Some(BASE), |&c| digit(c))?;
    if digit_b > digit_a + 1 {
        // `Math.round` of a positive half rounds up, as `f64::round` does.
        let mid = ((digit_a + digit_b) as f64 / 2.0).round() as usize;
        return Some((DIGITS[mid] as char).to_string());
    }
    if bb.len() > 1 {
        return Some((bb[0] as char).to_string());
    }
    let rest = midpoint(a.get(1..).unwrap_or(""), "")?;
    Some(format!("{}{rest}", DIGITS[digit_a] as char))
}

/// `pinOrderKeyBetween`: a key that sorts strictly between two neighbours; `None` bounds mean
/// the top of the section and the bottom of its keyed run. `None` when either key is corrupt
/// or they are out of order; callers then rewrite the section ([`plan_pinned_reorder`]).
pub fn pin_order_key_between(before: Option<&str>, after: Option<&str>) -> Option<String> {
    let a = before.unwrap_or("");
    let b = after.unwrap_or("");
    if (!a.is_empty() && !is_valid_order_key(a)) || (!b.is_empty() && !is_valid_order_key(b)) {
        return None;
    }
    if !b.is_empty() && a >= b {
        return None;
    }
    let tier = LEADING_ORDER_TIER;
    if let Some(b_rest) = b.strip_prefix(tier) {
        let a_rest = a.strip_prefix(tier).unwrap_or(a);
        return midpoint(a_rest, b_rest).map(|m| format!("{tier}{m}"));
    }
    if let Some(a_rest) = a.strip_prefix(tier) {
        return midpoint(a_rest, "").map(|m| format!("{tier}{m}"));
    }
    midpoint(a, b)
}

/// `topOfPinnedRunOrderKey` (`useThreadActions.ts`): the key for a newly pinned thread at the
/// top of the Pinned section, before the smallest key a pinned thread holds; `None` when that
/// key is corrupt (the pin then carries no key).
pub fn top_of_pinned_run_order_key(threads: &[Thread]) -> Option<String> {
    let first = threads
        .iter()
        .filter(|t| t.pinned_at_ms.is_some())
        .filter_map(|t| t.pin_order_key.as_deref())
        .min();
    pin_order_key_between(None, first)
}

/// `generateSpreadPinOrderKeys`: `count` evenly spread keys, each with room on both sides.
pub fn generate_spread_pin_order_keys(count: usize) -> Vec<String> {
    let mut width = 2u32;
    let mut space = (BASE as f64).powi(2);
    while space <= ((count + 1) * 2) as f64 {
        width += 1;
        space *= BASE as f64;
    }
    let step = space / (count + 1) as f64;
    (0..count)
        .map(|i| {
            let mut value = (step * (i + 1) as f64).round() as u64;
            if value % BASE as u64 == 0 {
                value += 1;
            }
            let mut key = vec![b'a'; width as usize];
            for slot in key.iter_mut().rev() {
                *slot = DIGITS[(value % BASE as u64) as usize];
                value /= BASE as u64;
            }
            String::from_utf8(key).unwrap_or_default()
        })
        .collect()
}

/// One order key to write: `thread.pin.reorder` or `thread.active.reorder`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderAssignment {
    pub thread: ThreadId,
    pub order_key: String,
}

/// `planPinnedReorder` (also used for Active): the keys to write so `ordered` (a section's rows
/// after `moved` was dropped in its new place) reads in that order. `keys` holds every row's
/// current key, hidden rows' too: their keys stay reserved, and only `ordered` rows get writes.
/// One write for the moved row when its neighbours' keys leave room, else a fresh spread over
/// the section (rows whose key already matches are skipped).
pub fn plan_pinned_reorder(
    ordered: &[ThreadId],
    keys: &HashMap<ThreadId, Option<String>>,
    moved: &ThreadId,
) -> Vec<OrderAssignment> {
    let visible: HashSet<&ThreadId> = ordered.iter().collect();
    let reserved: HashSet<&str> = keys
        .iter()
        .filter(|(id, _)| !visible.contains(id))
        .filter_map(|(_, key)| key.as_deref())
        .collect();
    let Some(index) = ordered.iter().position(|id| id == moved) else {
        return Vec::new();
    };
    let key_of = |id: &ThreadId| keys.get(id).and_then(|k| k.as_deref());
    let before = index.checked_sub(1).map(|i| &ordered[i]);
    let after = ordered.get(index + 1);
    let before_key = before.and_then(key_of);
    let after_key = after.and_then(key_of);
    let usable = (before.is_none() || before_key.is_some()) && (after.is_none() || after_key.is_some());
    if usable {
        let mut key = pin_order_key_between(before_key, after_key);
        while let Some(k) = key.as_deref().filter(|k| reserved.contains(k)) {
            key = pin_order_key_between(Some(k), after_key);
        }
        if let Some(order_key) = key {
            return vec![OrderAssignment {
                thread: moved.clone(),
                order_key,
            }];
        }
    }
    let spread: Vec<String> = generate_spread_pin_order_keys(ordered.len() + reserved.len())
        .into_iter()
        .filter(|key| !reserved.contains(key.as_str()))
        .take(ordered.len())
        .collect();
    ordered
        .iter()
        .zip(spread)
        .filter(|(id, key)| key_of(id) != Some(key.as_str()))
        .map(|(id, order_key)| OrderAssignment {
            thread: id.clone(),
            order_key,
        })
        .collect()
}

fn identity_tiebreak(a: &Thread, b: &Thread) -> std::cmp::Ordering {
    a.id.0
        .cmp(&b.id.0)
        .then_with(|| a.environment_id.cmp(&b.environment_id))
}

/// `sortPinnedThreadsByOrderKey`: keyed threads by key, then keyless ones newest first by
/// creation.
pub fn sort_pinned_threads_by_order_key<'a>(threads: &[&'a Thread]) -> Vec<&'a Thread> {
    let (mut keyed, mut keyless): (Vec<&Thread>, Vec<&Thread>) =
        threads.iter().partition(|t| t.pin_order_key.is_some());
    keyed.sort_by(|a, b| {
        a.pin_order_key
            .cmp(&b.pin_order_key)
            .then_with(|| identity_tiebreak(a, b))
    });
    keyless.sort_by(|a, b| {
        b.created_at_ms
            .max(0)
            .cmp(&a.created_at_ms.max(0))
            .then_with(|| identity_tiebreak(a, b))
    });
    keyed.extend(keyless);
    keyed
}

const IMPLIED_KEY_WIDTH: usize = 10;
/// `26 ** 10 - 1`.
const IMPLIED_KEY_MAX_MS: i64 = 141_167_095_653_375;

/// `activeThreadSortKey`: the thread's Active key, or for a thread nobody arranged an implied
/// key from its anchor (the later of creation and un-settling), newest first, in a tier ahead
/// of every arranged key. A move then only writes the moved thread.
pub fn active_thread_sort_key(thread: &Thread) -> String {
    if let Some(key) = &thread.active_order_key {
        return key.clone();
    }
    let anchor = thread
        .created_at_ms
        .max(0)
        .max(thread.unsettled_at_ms.unwrap_or(0).max(0));
    let mut value = IMPLIED_KEY_MAX_MS - anchor.clamp(0, IMPLIED_KEY_MAX_MS);
    let mut digits = [b'a'; IMPLIED_KEY_WIDTH];
    for slot in digits.iter_mut().rev() {
        *slot = DIGITS[(value % BASE as i64) as usize];
        value /= BASE as i64;
    }
    // A trailing "a" leaves no room to place a thread directly above this one.
    format!(
        "{LEADING_ORDER_TIER}{}n",
        String::from_utf8_lossy(&digits)
    )
}

/// `sortActiveThreadsByOrderKey`: by [`active_thread_sort_key`], then id, then environment.
pub fn sort_active_threads_by_order_key<'a>(threads: &[&'a Thread]) -> Vec<&'a Thread> {
    let mut keyed: Vec<(String, &Thread)> = threads
        .iter()
        .map(|t| (active_thread_sort_key(t), *t))
        .collect();
    keyed.sort_by(|(ka, a), (kb, b)| ka.cmp(kb).then_with(|| identity_tiebreak(a, b)));
    keyed.into_iter().map(|(_, t)| t).collect()
}

#[cfg(test)]
#[path = "thread_order_tests.rs"]
mod tests;
