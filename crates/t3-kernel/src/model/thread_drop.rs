//! Dragging a sidebar row to a new place: which section and order it lands in, and what that
//! asks of the server. Upstream: `apps/web/src/components/Sidebar.logic.ts`
//! (`resolveSidebarDropTarget`, `resolveSidebarDropVerb`, `planSidebarThreadDrop`) and
//! `Sidebar.tsx` (`handleThreadDragEnd`, which runs the plan; here [`ThreadDropPlan::intents`]).
//!
//! The default sidebar has the Working shelf on, so its Active section is time-ordered
//! (`activeTimeOrdered`): a drop inside Active changes nothing, and a drop into Active only
//! unpins, un-settles or wakes.

use std::collections::{HashMap, HashSet};

use super::{OrderAssignment, Thread, ThreadId, active_thread_sort_key, plan_pinned_reorder};
use crate::Intent;

/// `SidebarSection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SidebarSection {
    Pinned,
    Active,
    Working,
    Snoozed,
    Settled,
}

/// `SidebarListMarker`: the non-row items between sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarListMarker {
    PinnedHeader,
    ActivePlaceholder,
    SettledPlaceholder,
    PinnedDivider,
    WorkingHeader,
    SnoozedHeader,
    SettledHeader,
}

/// `SidebarListItem`: the sidebar's flat list, rows and markers in drawing order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SidebarListItem {
    Thread {
        thread: ThreadId,
        section: SidebarSection,
    },
    Marker(SidebarListMarker),
}

/// Where a drop lands (`SidebarDropTarget`): `section` is Pinned, Active or Settled, and the two
/// orders are the sections' rows with the dragged row moved into place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidebarDropTarget {
    pub section: SidebarSection,
    pub pinned_order: Vec<ThreadId>,
    pub active_order: Vec<ThreadId>,
}

/// `sectionAtSidebarSlot`.
fn section_at_slot(items: &[SidebarListItem], index: usize) -> SidebarSection {
    let mut section = SidebarSection::Pinned;
    for item in items.iter().take(index) {
        if let SidebarListItem::Marker(marker) = item {
            section = match marker {
                SidebarListMarker::PinnedDivider => SidebarSection::Active,
                SidebarListMarker::WorkingHeader => SidebarSection::Working,
                SidebarListMarker::SnoozedHeader => SidebarSection::Snoozed,
                SidebarListMarker::SettledHeader => SidebarSection::Settled,
                _ => section,
            };
        }
    }
    section
}

/// `resolveSidebarDropTarget`: the dragged row `active` let go over `over` (a row or a marker).
/// `None` over the Working or Snoozed shelf, or when either item is not in `items`.
pub fn resolve_sidebar_drop_target(
    items: &[SidebarListItem],
    active: &ThreadId,
    over: &SidebarListItem,
) -> Option<SidebarDropTarget> {
    let is_active =
        |item: &SidebarListItem| matches!(item, SidebarListItem::Thread { thread, .. } if thread == active);
    let active_index = items.iter().position(is_active)?;
    let over_index = items.iter().position(|item| item == over)?;
    let mut moved: Vec<SidebarListItem> = items.to_vec();
    let dragged = moved.remove(active_index);
    moved.insert(over_index.min(moved.len()), dragged);
    let section = section_at_slot(&moved, over_index);
    if matches!(section, SidebarSection::Working | SidebarSection::Snoozed) {
        return None;
    }
    let mut pinned_order = Vec::new();
    let mut active_order = Vec::new();
    let mut current = SidebarSection::Pinned;
    for item in &moved {
        match item {
            SidebarListItem::Marker(SidebarListMarker::PinnedDivider) => {
                current = SidebarSection::Active
            }
            SidebarListItem::Marker(
                SidebarListMarker::WorkingHeader
                | SidebarListMarker::SnoozedHeader
                | SidebarListMarker::SettledHeader,
            ) => break,
            SidebarListItem::Marker(_) => {}
            SidebarListItem::Thread { thread, .. } if current == SidebarSection::Pinned => {
                pinned_order.push(thread.clone())
            }
            SidebarListItem::Thread { thread, .. } => active_order.push(thread.clone()),
        }
    }
    Some(SidebarDropTarget {
        section,
        pinned_order,
        active_order,
    })
}

/// `SidebarDropVerb`: the label a drag shows for where it would land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarDropVerb {
    Pin,
    Unpin,
    Settle,
    Unsettle,
    Wake,
}

/// `resolveSidebarDropVerb`.
pub fn resolve_sidebar_drop_verb(
    from: SidebarSection,
    to: Option<SidebarSection>,
) -> Option<SidebarDropVerb> {
    use SidebarSection::*;
    let to = to?;
    if to == from || matches!(to, Working | Snoozed) {
        return None;
    }
    Some(match (from, to) {
        (_, Pinned) => SidebarDropVerb::Pin,
        (_, Settled) => SidebarDropVerb::Settle,
        (Pinned, _) => SidebarDropVerb::Unpin,
        (Settled, _) => SidebarDropVerb::Unsettle,
        _ => SidebarDropVerb::Wake,
    })
}

/// What a drop asks of the server (`SidebarThreadDropPlan`). Turn it into intents with
/// [`ThreadDropPlan::intents`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadDropPlan {
    None,
    ReorderPinned {
        order: Vec<ThreadId>,
        assignments: Vec<OrderAssignment>,
    },
    Pin {
        order: Vec<ThreadId>,
        /// `None`: the top of the pinned run.
        order_key: Option<String>,
        extra_assignments: Vec<OrderAssignment>,
    },
    MoveActive {
        /// `None` when Active is time-ordered.
        order: Option<Vec<ThreadId>>,
        assignments: Vec<OrderAssignment>,
        unpin: bool,
        unsettle: bool,
        unsnooze: bool,
    },
    Settle,
}

impl ThreadDropPlan {
    /// The intents `Sidebar.tsx`'s `handleThreadDragEnd` sends for this plan, in its order; push
    /// them all, in this order. Empty for [`ThreadDropPlan::None`].
    pub fn intents(&self, thread: &ThreadId) -> Vec<Intent> {
        let pinned = |a: &OrderAssignment| Intent::ReorderPinnedThread {
            thread: a.thread.clone(),
            order_key: a.order_key.clone(),
        };
        match self {
            ThreadDropPlan::None => Vec::new(),
            ThreadDropPlan::Settle => vec![Intent::SettleThread(thread.clone())],
            ThreadDropPlan::ReorderPinned { assignments, .. } => {
                assignments.iter().map(pinned).collect()
            }
            ThreadDropPlan::Pin {
                order_key,
                extra_assignments,
                ..
            } => std::iter::once(Intent::PinThread {
                thread: thread.clone(),
                order_key: order_key.clone(),
            })
            .chain(extra_assignments.iter().map(pinned))
            .collect(),
            ThreadDropPlan::MoveActive {
                assignments,
                unpin,
                unsettle,
                unsnooze,
                ..
            } => {
                let mut out = Vec::new();
                if *unpin {
                    out.push(Intent::UnpinThread(thread.clone()));
                }
                if *unsettle {
                    out.push(Intent::UnsettleThread(thread.clone()));
                }
                if *unsnooze {
                    out.push(Intent::UnsnoozeThread(thread.clone()));
                }
                out.extend(assignments.iter().map(|a| Intent::ReorderActiveThread {
                    thread: a.thread.clone(),
                    order_key: a.order_key.clone(),
                }));
                out
            }
        }
    }
}

/// Everything [`plan_sidebar_thread_drop`] reads (`planSidebarThreadDrop`'s input).
#[derive(Clone, Copy, Debug)]
pub struct ThreadDropInput<'a> {
    pub active: &'a ThreadId,
    pub active_section: SidebarSection,
    /// Whether the dragged thread is pinned (its section may be Snoozed and still be pinned).
    pub active_pinned: bool,
    pub active_settled: bool,
    /// The server can settle (upstream: its config has loaded). `true` in rt3c once connected.
    pub supports_settlement: bool,
    pub target: &'a SidebarDropTarget,
    /// The Pinned section's rows before the drop.
    pub pinned_order: &'a [ThreadId],
    /// Every thread's pin key ([`sidebar_order_keys`]).
    pub pinned_keys: &'a HashMap<ThreadId, Option<String>>,
    /// Rows whose server can store a pin order; `None`: all of them.
    pub reorderable: Option<&'a HashSet<ThreadId>>,
    /// The Active section's rows before the drop.
    pub active_order: &'a [ThreadId],
    /// Every thread's Active key ([`sidebar_order_keys`]).
    pub active_keys: &'a HashMap<ThreadId, Option<String>>,
    pub active_reorderable: Option<&'a HashSet<ThreadId>>,
    /// Active is ordered by time, not by keys: `true` in the default sidebar (Working shelf on).
    pub active_time_ordered: bool,
}

/// `pinnedKeysById` and `activeKeysById` from `Sidebar.tsx`: every thread's stored pin and
/// Active keys, with the Active section's rows (`active`) taking their sort key (an implied key
/// for an unarranged row).
pub fn sidebar_order_keys(
    threads: &[Thread],
    active: &[&Thread],
) -> (
    HashMap<ThreadId, Option<String>>,
    HashMap<ThreadId, Option<String>>,
) {
    let pinned = threads
        .iter()
        .map(|t| (t.id.clone(), t.pin_order_key.clone()))
        .collect();
    let mut active_keys: HashMap<ThreadId, Option<String>> = threads
        .iter()
        .map(|t| (t.id.clone(), t.active_order_key.clone()))
        .collect();
    for t in active {
        active_keys.insert(t.id.clone(), Some(active_thread_sort_key(t)));
    }
    (pinned, active_keys)
}

/// The keys to write so `order` reads in that order, or `None` when the rows whose server can't
/// store an order make that impossible (`arrange` in `planSidebarThreadDrop`).
fn arrange(
    input: &ThreadDropInput<'_>,
    order: &[ThreadId],
    keys: &HashMap<ThreadId, Option<String>>,
    writable: Option<&HashSet<ThreadId>>,
) -> Option<Vec<OrderAssignment>> {
    let Some(writable) = writable else {
        return Some(plan_pinned_reorder(order, keys, input.active));
    };
    if !writable.contains(input.active) {
        return None;
    }
    let has_key = |id: &ThreadId| keys.get(id).is_some_and(Option::is_some);
    let filtered: Vec<ThreadId> = order
        .iter()
        .filter(|id| writable.contains(*id) || has_key(id))
        .cloned()
        .collect();
    let assignments = plan_pinned_reorder(&filtered, keys, input.active);
    if assignments.iter().any(|a| !writable.contains(&a.thread)) {
        return None;
    }
    // Keyless Active rows sort before keyed rows; keyless Pinned rows sort after them.
    // Materializing any row across a frozen keyless boundary cannot persist that position.
    let assigned: HashSet<&ThreadId> = assignments.iter().map(|a| &a.thread).collect();
    let mut frozen_before = false;
    let mut assigned_before = false;
    for id in order {
        let frozen = !writable.contains(id) && !has_key(id);
        let is_assigned = assigned.contains(id);
        if (input.target.section == SidebarSection::Active && frozen && assigned_before)
            || (input.target.section == SidebarSection::Pinned && is_assigned && frozen_before)
        {
            return None;
        }
        frozen_before |= frozen;
        assigned_before |= is_assigned;
    }
    Some(assignments)
}

/// `planSidebarThreadDrop`: what dropping `input.active` on `input.target` asks for.
pub fn plan_sidebar_thread_drop(input: &ThreadDropInput<'_>) -> ThreadDropPlan {
    use SidebarSection::*;
    let target = input.target;
    if input.active_section == Working {
        return ThreadDropPlan::None;
    }
    if !input.supports_settlement && (target.section == Settled || input.active_settled) {
        return ThreadDropPlan::None;
    }
    match target.section {
        Settled => {
            if input.active_section == Settled {
                ThreadDropPlan::None
            } else {
                ThreadDropPlan::Settle
            }
        }
        Pinned => {
            let order = &target.pinned_order;
            if input.active_section == Pinned && order.as_slice() == input.pinned_order {
                return ThreadDropPlan::None;
            }
            let Some(assignments) = arrange(input, order, input.pinned_keys, input.reorderable)
            else {
                return ThreadDropPlan::None;
            };
            if input.active_section == Pinned {
                return if assignments.is_empty() {
                    ThreadDropPlan::None
                } else {
                    ThreadDropPlan::ReorderPinned {
                        order: order.clone(),
                        assignments,
                    }
                };
            }
            let order_key = assignments
                .iter()
                .find(|a| &a.thread == input.active)
                .map(|a| a.order_key.clone());
            let extra_assignments = if input.active_pinned {
                assignments
            } else {
                assignments
                    .into_iter()
                    .filter(|a| &a.thread != input.active)
                    .collect()
            };
            ThreadDropPlan::Pin {
                order: order.clone(),
                order_key,
                extra_assignments,
            }
        }
        // Working and Snoozed never come out of `resolve_sidebar_drop_target`; read as Active.
        Active | Working | Snoozed => {
            let lifecycle = |order, assignments| ThreadDropPlan::MoveActive {
                order,
                assignments,
                unpin: input.active_pinned,
                unsettle: input.active_settled,
                unsnooze: input.active_section == Snoozed,
            };
            if input.active_time_ordered {
                return if input.active_section == Active {
                    ThreadDropPlan::None
                } else {
                    lifecycle(None, Vec::new())
                };
            }
            let order = &target.active_order;
            if input.active_section == Active && order.as_slice() == input.active_order {
                return ThreadDropPlan::None;
            }
            match arrange(input, order, input.active_keys, input.active_reorderable) {
                Some(assignments) => lifecycle(Some(order.clone()), assignments),
                None => ThreadDropPlan::None,
            }
        }
    }
}

#[cfg(test)]
#[path = "thread_drop_tests.rs"]
mod tests;
