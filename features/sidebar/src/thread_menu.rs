//! The thread card's context menu: which rows it shows, in which order, enabled or disabled.
//! Port of `buildThreadActionMenuItems` from upstream
//! `apps/web/src/components/threadActionMenu.logic.ts` (T3 Code 23edd5bf83), with the cases from
//! `threadActionMenu.logic.test.ts` as tests at the bottom.
//!
//! Only the default settings are ported, and only rows whose action has an intent in
//! `t3_kernel::Intent`. Left out (and listed on the card as still differing): "New thread on
//! branch", "Find in thread", "Filter by project", project settings, "Share with guest", "Move to
//! project…", "Continue on another machine…", "Turn into project", "Auto-settle behavior" and the
//! custom snooze entry (the custom-time dialog is not built yet).

use rune::Icon;
use t3_kernel::SnoozePreset;
use t3_ui::icons;

use crate::icons as row_icons;

/// A row's action. The menu view turns each into an `Intent` (or a rename/delete phase).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ItemId {
    Pin,
    Unpin,
    Settle,
    Unsettle,
    Snooze,
    /// One preset in the snooze submenu; the id is re-picked at the moment of choice, so a
    /// duration starts then (upstream `pickSnoozePreset`).
    SnoozePreset(String),
    Unsnooze,
    Rename,
    RegenerateTitle,
    MarkUnread,
    Copy,
    CopyPath,
    CopyBranch,
    CopyThread,
    CopyThreadId,
    Archive,
    Delete,
}

impl ItemId {
    /// `threadActionRequiresOperate`: local navigation, read markers and copying stay available
    /// to read-only clients.
    pub fn requires_operate(&self) -> bool {
        !matches!(
            self,
            Self::MarkUnread
                | Self::Copy
                | Self::CopyPath
                | Self::CopyBranch
                | Self::CopyThread
                | Self::CopyThreadId
        )
    }

    /// `isThreadTriageAction`: settle, snooze and their undo are the actions a triage scope may
    /// still take.
    pub fn is_triage(&self) -> bool {
        matches!(
            self,
            Self::Settle | Self::Unsettle | Self::Snooze | Self::SnoozePreset(_) | Self::Unsnooze
        )
    }
}

/// A row, or a submenu trigger with its rows. Mirrors upstream's `ContextMenuItem`.
#[derive(Clone, Debug)]
pub struct MenuItem {
    pub id: ItemId,
    pub label: String,
    pub icon: Option<&'static Icon>,
    /// `MenuItemDetail`, such as a snooze preset's wake time.
    pub detail: Option<String>,
    pub disabled: bool,
    pub destructive: bool,
    /// Upstream `separatorBefore`: the menu draws a rule above this row.
    pub separator_before: bool,
    pub children: Vec<MenuItem>,
}

impl MenuItem {
    fn new(id: ItemId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: None,
            detail: None,
            disabled: false,
            destructive: false,
            separator_before: false,
            children: Vec::new(),
        }
    }

    fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    fn separator_before(mut self) -> Self {
        self.separator_before = true;
        self
    }

    fn children(mut self, children: Vec<MenuItem>) -> Self {
        self.children = children;
        self
    }
}

/// `ThreadActionMenuState`, for the default settings: no project filter, guest links or
/// cross-machine moves, and every server capability present.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadActionMenuState {
    pub can_operate: bool,
    /// Settle, snooze and their undo stay available until the host denies the operate scope.
    pub can_triage: bool,
    /// False where no inline title editor is rendered, such as sidebar search results.
    pub can_rename: bool,
    pub branch: Option<String>,
    pub is_pinned: bool,
    pub is_settled: bool,
    pub is_snoozed: bool,
    pub can_snooze_now: bool,
    pub is_regenerating_title: bool,
    /// Archive rejects attached providers, so disable it while running.
    pub is_running: bool,
    /// The server marks unread against the latest run's completion, so in-flight runs cannot be.
    pub has_completed_run: bool,
    pub supports: Supports,
    pub snooze_presets: Vec<SnoozePreset>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supports {
    pub settlement: bool,
    pub snooze: bool,
    pub pinning: bool,
    pub title_regeneration: bool,
}

impl Default for Supports {
    fn default() -> Self {
        Self {
            settlement: true,
            snooze: true,
            pinning: true,
            title_regeneration: true,
        }
    }
}

impl ThreadActionMenuState {
    /// The default settings applied to `thread` at `now_ms`.
    pub fn for_thread(
        thread: &t3_kernel::Thread,
        now_ms: i64,
        snooze_presets: Vec<SnoozePreset>,
    ) -> Self {
        Self {
            can_operate: true,
            can_triage: true,
            can_rename: true,
            branch: thread.branch.clone(),
            is_pinned: thread.pinned_at_ms.is_some(),
            is_settled: thread.settled,
            is_snoozed: crate::status::effective_snoozed(thread, now_ms),
            can_snooze_now: t3_kernel::can_snooze(thread),
            is_regenerating_title: false,
            is_running: !t3_kernel::can_archive_thread(thread),
            has_completed_run: thread.completed_at_ms.is_some() && !thread.latest_run_stopped,
            supports: Supports::default(),
            snooze_presets,
        }
    }
}

/// [`build_thread_action_menu_items`] with the default state.
pub fn build_thread_action_menu(state: &ThreadActionMenuState) -> Vec<MenuItem> {
    let mut items: Vec<MenuItem> = Vec::new();

    if state.supports.pinning {
        items.push(if state.is_pinned {
            MenuItem::new(ItemId::Unpin, "Unpin thread").icon(&row_icons::PIN_OFF)
        } else {
            MenuItem::new(ItemId::Pin, "Pin thread").icon(&icons::PIN)
        });
    }

    if state.supports.settlement {
        items.push(if state.is_settled {
            MenuItem::new(ItemId::Unsettle, "Un-settle thread").icon(&icons::CIRCLE_CHECK)
        } else {
            MenuItem::new(ItemId::Settle, "Settle thread").icon(&icons::CIRCLE_CHECK)
        });
    }

    if state.supports.snooze {
        items.push(if state.is_snoozed {
            MenuItem::new(ItemId::Unsnooze, "Wake thread").icon(&row_icons::CLOCK)
        } else {
            let presets = state
                .snooze_presets
                .iter()
                .map(|preset| {
                    MenuItem::new(ItemId::SnoozePreset(preset.id.clone()), &preset.label)
                        .detail(&preset.when_label)
                })
                .collect();
            MenuItem::new(ItemId::Snooze, "Snooze")
                .icon(&row_icons::CLOCK)
                .disabled(!state.can_snooze_now)
                .children(presets)
        });
    }

    items.push(
        MenuItem::new(ItemId::Rename, "Rename thread")
            .icon(&row_icons::PENCIL)
            .disabled(!state.can_rename)
            .separator_before(),
    );

    if state.supports.title_regeneration {
        items.push(
            MenuItem::new(
                ItemId::RegenerateTitle,
                if state.is_regenerating_title {
                    "Regenerating…"
                } else {
                    "Regenerate title"
                },
            )
            .icon(&row_icons::REFRESH_CW)
            .disabled(state.is_regenerating_title),
        );
    }

    if state.has_completed_run && !state.is_running {
        items.push(MenuItem::new(ItemId::MarkUnread, "Mark unread").icon(&row_icons::MAIL_OPEN));
    }

    let mut copy = vec![
        MenuItem::new(ItemId::CopyPath, "Path").icon(&icons::FOLDER),
        MenuItem::new(ItemId::CopyThread, "Thread").icon(&row_icons::MESSAGE_SQUARE),
        MenuItem::new(ItemId::CopyThreadId, "Thread ID").icon(&row_icons::HASH),
    ];
    if state.branch.is_some() {
        copy.insert(
            1,
            MenuItem::new(ItemId::CopyBranch, "Branch").icon(&icons::GIT_BRANCH),
        );
    }
    items.push(
        MenuItem::new(ItemId::Copy, "Copy")
            .icon(&icons::COPY)
            .separator_before()
            .children(copy),
    );

    items.push(
        MenuItem::new(ItemId::Archive, "Archive thread")
            .icon(&icons::ARCHIVE)
            .disabled(state.is_running)
            .separator_before(),
    );
    items.push(
        MenuItem::new(ItemId::Delete, "Delete")
            .icon(&row_icons::TRASH)
            .destructive(),
    );

    if state.can_operate {
        return items;
    }
    items
        .into_iter()
        .map(|item| {
            let locked = item.id.requires_operate() && !(state.can_triage && item.id.is_triage());
            if !locked {
                return item;
            }
            MenuItem {
                disabled: true,
                children: item
                    .children
                    .into_iter()
                    .map(|child| MenuItem {
                        disabled: true,
                        ..child
                    })
                    .collect(),
                ..item
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset() -> SnoozePreset {
        SnoozePreset {
            id: "after:60".into(),
            label: "In 1 hour".into(),
            when_label: "3:00 PM".into(),
            snoozed_until_ms: 1_000,
        }
    }

    fn base_state() -> ThreadActionMenuState {
        ThreadActionMenuState {
            can_operate: true,
            // Upstream's test state leaves `canTriage` unset; `for_thread` sets it with the
            // operate scope.
            can_triage: false,
            can_rename: true,
            branch: None,
            is_pinned: false,
            is_settled: false,
            is_snoozed: false,
            can_snooze_now: true,
            is_regenerating_title: false,
            is_running: false,
            has_completed_run: true,
            supports: Supports::default(),
            snooze_presets: vec![preset()],
        }
    }

    fn ids(items: &[MenuItem]) -> Vec<ItemId> {
        items.iter().map(|item| item.id.clone()).collect()
    }

    fn disabled(items: &[MenuItem]) -> Vec<ItemId> {
        items
            .iter()
            .filter(|item| item.disabled)
            .map(|item| item.id.clone())
            .collect()
    }

    /// "disables both lifecycle directions without permission (reversed: %s)". Upstream's list
    /// also names `auto-settle`, which this build leaves out with its parent menu row.
    #[test]
    fn disables_both_lifecycle_directions_without_permission() {
        for reversed in [false, true] {
            let mut state = base_state();
            state.can_operate = false;
            state.is_pinned = reversed;
            state.is_settled = reversed;
            state.is_snoozed = reversed;
            let items = build_thread_action_menu(&state);
            let mut expected: Vec<ItemId> = if reversed {
                vec![
                    ItemId::Unpin,
                    ItemId::Unsettle,
                    ItemId::Unsnooze,
                    ItemId::Rename,
                    ItemId::RegenerateTitle,
                    ItemId::Archive,
                    ItemId::Delete,
                ]
            } else {
                vec![
                    ItemId::Pin,
                    ItemId::Settle,
                    ItemId::Snooze,
                    ItemId::Rename,
                    ItemId::RegenerateTitle,
                    ItemId::Archive,
                    ItemId::Delete,
                ]
            };
            expected.sort();
            let mut got = disabled(&items);
            got.sort();
            assert_eq!(got, expected);
            let snooze = items.iter().find(|item| item.id == ItemId::Snooze);
            assert!(
                snooze.is_none_or(|item| item.children.iter().all(|child| child.disabled)),
                "every snooze preset is disabled too"
            );
        }
    }

    /// "disables archive, moving and turning into a project while the thread is running": moving
    /// and turning into a project are not in this build, so archive is the row left to check.
    #[test]
    fn disables_archive_while_running() {
        let items = build_thread_action_menu(&ThreadActionMenuState {
            is_running: true,
            ..base_state()
        });
        assert_eq!(
            items
                .iter()
                .find(|item| item.id == ItemId::Archive)
                .map(|item| item.disabled),
            Some(true)
        );
    }

    /// "omits mark unread while the thread is running" and "before any run has completed".
    #[test]
    fn omits_mark_unread_while_running_or_before_a_completed_run() {
        for overrides in [
            ThreadActionMenuState {
                is_running: true,
                ..base_state()
            },
            ThreadActionMenuState {
                has_completed_run: false,
                ..base_state()
            },
        ] {
            let items = build_thread_action_menu(&overrides);
            assert!(!ids(&items).contains(&ItemId::MarkUnread));
        }
    }

    /// "disables only rename where no inline title editor exists".
    #[test]
    fn disables_only_rename_without_an_inline_editor() {
        let items = build_thread_action_menu(&ThreadActionMenuState {
            can_rename: false,
            ..base_state()
        });
        assert_eq!(disabled(&items), [ItemId::Rename]);
    }

    /// The menu's order and separators for a default active thread.
    #[test]
    fn lists_the_default_rows_with_upstream_separators() {
        let items = build_thread_action_menu(&ThreadActionMenuState {
            branch: Some("t3/t-2".into()),
            ..base_state()
        });
        assert_eq!(
            ids(&items),
            [
                ItemId::Pin,
                ItemId::Settle,
                ItemId::Snooze,
                ItemId::Rename,
                ItemId::RegenerateTitle,
                ItemId::MarkUnread,
                ItemId::Copy,
                ItemId::Archive,
                ItemId::Delete,
            ]
        );
        let separated: Vec<ItemId> = items
            .iter()
            .filter(|item| item.separator_before)
            .map(|item| item.id.clone())
            .collect();
        assert_eq!(separated, [ItemId::Rename, ItemId::Copy, ItemId::Archive]);
        let copy = items.iter().find(|item| item.id == ItemId::Copy).unwrap();
        assert_eq!(
            ids(&copy.children),
            [
                ItemId::CopyPath,
                ItemId::CopyBranch,
                ItemId::CopyThread,
                ItemId::CopyThreadId
            ]
        );
    }
}
