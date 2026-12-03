//! Filtering and ranking for the command palette, ported from upstream
//! `apps/web/src/components/CommandPalette.logic.ts` (`filterCommandPaletteGroups`,
//! `buildCommandPaletteRows`, `findHighlightedCommandPaletteItem`, `enumerateCommandPaletteItems`)
//! at T3 Code 23edd5bf83.

use t3_kernel::AppState;

use crate::logic::{
    Group, Item, PALETTE_SECONDARY_LIMIT, PALETTE_THREAD_LIMIT, active_groups, close, execute,
};
use crate::search::{
    Rank, fold_search_query, match_class, score_search_terms, score_thread_search,
};

/// Upstream `CommandPaletteRow`: group labels and rows share one virtual list.
#[derive(Clone, Debug)]
pub enum RowKind {
    Label {
        label: String,
        first: bool,
    },
    Item {
        item: Item,
        item_index: Option<usize>,
    },
}

#[derive(Clone, Debug)]
pub struct Row {
    pub key: String,
    pub kind: RowKind,
}

/// `buildCommandPaletteRows`: flat rows for the virtual list, and the value order used by
/// Enter and the arrow keys. Disabled rows are not selectable.
pub fn build_rows(groups: &[Group]) -> (Vec<Row>, Vec<String>, Vec<usize>) {
    let mut rows = Vec::new();
    let mut item_values = Vec::new();
    let mut row_index_by_item = Vec::new();
    for group in groups {
        if !group.label.is_empty() {
            rows.push(Row {
                key: format!("group:{}", group.value),
                kind: RowKind::Label {
                    label: group.label.clone(),
                    first: rows.is_empty(),
                },
            });
        }
        for item in &group.items {
            let item_index = (!item.disabled).then(|| item_values.len());
            if item_index.is_some() {
                item_values.push(item.value.clone());
                row_index_by_item.push(rows.len());
            }
            rows.push(Row {
                key: format!("{}:{}", group.value, item.value),
                kind: RowKind::Item {
                    item: item.clone(),
                    item_index,
                },
            });
        }
    }
    (rows, item_values, row_index_by_item)
}

/// `findHighlightedCommandPaletteItem`.
pub fn find_highlighted(groups: &[Group], value: Option<&str>) -> Option<Item> {
    let value = value?;
    groups
        .iter()
        .flat_map(|group| &group.items)
        .find(|item| item.value == value && !item.disabled)
        .cloned()
}

/// What a row search reads from the model besides its own groups.
pub struct FilterInput<'a> {
    pub active_groups: &'a [Group],
    pub query: &'a str,
    pub in_submenu: bool,
    /// Submenu options join the root search, and a submenu with no match falls back to it.
    pub all_options: Option<AllOptions<'a>>,
    pub project_search_items: &'a [Item],
    pub settings_search_items: &'a [Item],
    pub thread_search_items: &'a [Item],
    pub now: i64,
}

pub struct AllOptions<'a> {
    pub root_groups: &'a [Group],
    pub nested_items: &'a [Item],
}

fn score_item(item: &Item, query: &str, now: i64, typos: bool) -> Option<Rank> {
    if let Some(thread) = &item.thread {
        return score_thread_search(query, thread, now, typos);
    }
    let name = item.search_title.as_deref().unwrap_or(&item.title);
    let mut terms: Vec<&str> = Vec::new();
    if item.search_terms.first().map(String::as_str) != Some(name) {
        terms.push(name);
    }
    terms.extend(item.search_terms.iter().map(String::as_str));
    let mut rank = score_search_terms(query, &terms, typos)?;
    // Ranges index the first term, so a styled title only has them when it is that term.
    if item.title != terms.first().copied().unwrap_or_default() {
        rank.has_ranges = false;
    }
    Some(rank)
}

struct RankedGroup {
    group: Group,
    ranked: Vec<(Item, Rank)>,
    best: i32,
    order: usize,
}

fn rank_groups(groups: &[Group], query: &str, now: i64, typos: bool) -> Vec<RankedGroup> {
    let mut ranked: Vec<RankedGroup> = groups
        .iter()
        .enumerate()
        .filter_map(|(order, group)| {
            let items: Vec<(Item, Rank)> = group
                .items
                .iter()
                .filter_map(|item| {
                    // Threads rank against their own fields, with the fixture's fixed "now".
                    score_item(item, query, now, typos).map(|rank| (item.clone(), rank))
                })
                .collect();
            if items.is_empty() {
                return None;
            }
            let best = items
                .iter()
                .map(|(_, rank)| match_class(rank.ranked_quality()))
                .max()
                .unwrap_or_default();
            Some(RankedGroup {
                group: group.clone(),
                ranked: items,
                best,
                order,
            })
        })
        .collect();
    ranked.sort_by(|left, right| {
        right
            .best
            .cmp(&left.best)
            .then(left.order.cmp(&right.order))
    });
    ranked
}

fn sort_items(ranked: &mut [(Item, Rank)]) {
    ranked.sort_by(|(_, left), (_, right)| {
        right
            .word_match()
            .cmp(&left.word_match())
            .then(match_class(right.quality).cmp(&match_class(left.quality)))
            .then(right.whole_word().cmp(&left.whole_word()))
            .then(
                right
                    .score
                    .partial_cmp(&left.score)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    // Secondary rows (the open thread) stay below the rest; the sort is stable.
    ranked.sort_by_key(|(item, _)| item.secondary);
}

/// `filterCommandPaletteGroups`. Message search and match hints are not built: rt3c has no
/// server-side message index, so no "In messages" group appears.
pub fn filter_groups(input: &FilterInput<'_>) -> Vec<Group> {
    if let Some(all) = &input.all_options {
        if input.in_submenu {
            let scoped = filter_groups(&FilterInput {
                active_groups: input.active_groups,
                query: input.query,
                in_submenu: false,
                all_options: None,
                project_search_items: &[],
                settings_search_items: &[],
                thread_search_items: &[],
                now: input.now,
            });
            if !scoped.is_empty() || input.query.trim().is_empty() {
                return scoped;
            }
            return filter_groups(&FilterInput {
                active_groups: all.root_groups,
                query: input.query,
                in_submenu: false,
                all_options: None,
                project_search_items: input.project_search_items,
                settings_search_items: input.settings_search_items,
                thread_search_items: input.thread_search_items,
                now: input.now,
            });
        }
    }

    let is_actions_filter = input.query.starts_with('>');
    let search_query = if is_actions_filter {
        &input.query[1..]
    } else {
        input.query
    };
    let normalized = fold_search_query(search_query);

    if normalized.is_empty() {
        if is_actions_filter {
            return input
                .active_groups
                .iter()
                .filter(|group| group.value == "actions")
                .cloned()
                .collect();
        }
        return input.active_groups.to_vec();
    }

    let mut base: Vec<Group> = input.active_groups.to_vec();
    if is_actions_filter {
        base.retain(|group| group.value == "actions");
    } else if !input.in_submenu {
        base.retain(|group| group.value != "recent-threads");
    }

    let mut searchable = base;
    let searches_everything = !input.in_submenu && !is_actions_filter;
    // On equal match classes, groups keep this order: commands, suggestions, then threads.
    if searches_everything {
        if let Some(all) = &input.all_options {
            if !all.nested_items.is_empty() {
                searchable.push(Group {
                    value: "nested-search".into(),
                    label: "Suggestions".into(),
                    items: all.nested_items.to_vec(),
                });
            }
        }
        if !input.thread_search_items.is_empty() {
            searchable.push(Group {
                value: "threads-search".into(),
                label: "Threads".into(),
                items: input.thread_search_items.to_vec(),
            });
        }
        if !input.project_search_items.is_empty() {
            searchable.push(Group {
                value: "projects-search".into(),
                label: "Projects".into(),
                items: input.project_search_items.to_vec(),
            });
        }
        if !input.settings_search_items.is_empty() {
            searchable.push(Group {
                value: "settings-search".into(),
                label: "Settings".into(),
                items: input.settings_search_items.to_vec(),
            });
        }
    }

    let mut ranked = rank_groups(&searchable, &normalized, input.now, false);
    // Typos only without word-start matches: beside real matches they add noise.
    if !ranked
        .iter()
        .any(|group| group.ranked.iter().any(|(_, rank)| rank.strong))
    {
        ranked = rank_groups(&searchable, &normalized, input.now, true);
    }
    let threads_match = ranked
        .iter()
        .any(|group| group.group.value == "threads-search");

    let mut groups = Vec::new();
    for group in ranked {
        let limit = if group.group.value == "threads-search" {
            PALETTE_THREAD_LIMIT
        } else if group.group.value == "nested-search" || (searches_everything && threads_match) {
            PALETTE_SECONDARY_LIMIT
        } else {
            group.ranked.len()
        };
        let mut items = group.ranked;
        sort_items(&mut items);
        items.truncate(limit);
        groups.push(Group {
            value: group.group.value,
            label: group.group.label,
            items: items.into_iter().map(|(item, _)| item).collect(),
        });
    }
    groups
}

/// The filtered groups for the current palette state.
pub fn visible_groups(s: &AppState) -> Vec<Group> {
    let Some(state) = s.slots.get::<crate::logic::PaletteState>() else {
        return Vec::new();
    };
    if !state.open {
        return Vec::new();
    }
    let query = state.query_text().to_owned();
    let active = active_groups(s, state);
    let root = crate::logic::root_groups(s);
    let threads = crate::logic::thread_items(s);
    let projects = crate::logic::project_search_items(s);
    let nested = crate::logic::build_nested_search_items(&crate::logic::action_items(s), &query);
    let all = (!query.trim().is_empty()).then_some(AllOptions {
        root_groups: &root,
        nested_items: &nested,
    });
    filter_groups(&FilterInput {
        active_groups: &active,
        query: &query,
        in_submenu: state.view().is_some(),
        all_options: all,
        project_search_items: &projects,
        settings_search_items: &[],
        thread_search_items: &threads,
        now: s.model.now_ms,
    })
}

/// The row for an item value, for the keyboard and the scroll request.
pub fn row_for_item_value(rows: &[Row], value: &str) -> Option<usize> {
    rows.iter().position(|row| match &row.kind {
        RowKind::Item { item, .. } => item.value == value,
        RowKind::Label { .. } => false,
    })
}

/// The virtual-list key of an item's row (`buildCommandPaletteRows` uses `group:value`).
pub fn row_key_for_item_value(rows: &[Row], value: &str) -> Option<String> {
    row_for_item_value(rows, value).map(|index| rows[index].key.clone())
}

/// Move the typed highlight by `step` through the selectable rows. `None` means the first row
/// is auto-highlighted, so Down moves past it and Up wraps to the last.
pub fn move_highlight(
    groups: &[Group],
    current: Option<&str>,
    step: i32,
) -> Option<(String, Item)> {
    let values: Vec<(String, Item)> = groups
        .iter()
        .flat_map(|group| &group.items)
        .filter(|item| !item.disabled)
        .map(|item| (item.value.clone(), item.clone()))
        .collect();
    if values.is_empty() {
        return None;
    }
    let position = current.and_then(|value| values.iter().position(|(v, _)| v == value));
    let next = match (position, step.signum()) {
        (Some(position), 1) => (position + 1) % values.len(),
        (Some(0), -1) => values.len() - 1,
        (Some(position), -1) => position - 1,
        // `None` is the auto-highlighted first row, so Down moves past it.
        (None, 1) => 1 % values.len(),
        (None, _) => values.len() - 1,
        _ => return None,
    };
    Some(values[next].clone())
}

/// Run the effective row on Enter. Upstream falls back to the auto-highlighted first row.
pub fn run_effective(s: &mut AppState, groups: &[Group], highlighted: Option<&str>) -> bool {
    let item = find_highlighted(groups, highlighted).or_else(|| {
        groups
            .iter()
            .flat_map(|group| &group.items)
            .find(|item| !item.disabled)
            .cloned()
    });
    if let Some(item) = item {
        execute(s, item);
        true
    } else {
        false
    }
}

/// Close and run nothing, used by the backdrop and the second Escape.
pub fn dismiss(s: &mut AppState) {
    close(s);
}

#[cfg(test)]
mod tests;
