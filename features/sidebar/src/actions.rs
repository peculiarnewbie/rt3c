//! The thread row's modes and transitions: hovered (its snooze/settle controls show), its snooze
//! menu open, the context menu open (with one submenu), renaming, or confirming a delete. One
//! `State` enum carries each mode's own data and [`step`] is the only transition, returning the
//! intents the transition asks for. Upstream `apps/web/src/components/sidebar/SidebarThreadRow.tsx`
//! (hover controls and the snooze menu), `apps/web/src/components/Sidebar.tsx`
//! (`renamingThreadRef` and the delete confirmation) and `threadActionMenu.logic.ts`, at
//! `UPSTREAM`.

use rune::TextEdit;
use rune::machine::Effects;
use t3_kernel::{AppState, Intent, SnoozePreset, Thread, ThreadId};

use crate::SidebarState;

/// The submenu open inside the context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submenu {
    Snooze,
    Copy,
}

/// A picked context-menu action, already resolved to its value (a snooze's wake instant).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Pin,
    Unpin,
    Settle,
    Unsettle,
    Snooze(i64),
    Unsnooze,
    RegenerateTitle,
    MarkUnread,
    CopyPath,
    CopyBranch,
    CopyThread,
    CopyThreadId,
    Archive,
}

/// What the row is doing. Closed menus, no hover and no editor is [`State::Idle`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    /// The pointer is over the thread's card, so its hover controls show.
    Hover { thread: ThreadId },
    /// The card's snooze button opened its menu; the presets were resolved when it opened.
    SnoozeMenu {
        thread: ThreadId,
        presets: Vec<SnoozePreset>,
    },
    /// A right-click (or the Menu key) opened the thread's context menu at a window point.
    /// `from_search` turns off rename, which needs the row's inline editor (upstream's
    /// `canRename: !fromSearch`).
    Menu {
        thread: ThreadId,
        at: [f32; 2],
        submenu: Option<Submenu>,
        presets: Vec<SnoozePreset>,
        from_search: bool,
    },
    /// The title is an inline field. `original` is the title the edit started from.
    Renaming {
        thread: ThreadId,
        edit: TextEdit,
        original: String,
    },
    /// The delete confirmation alert is open.
    ConfirmDelete { thread: ThreadId },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Hover {
        thread: ThreadId,
        inside: bool,
    },
    OpenSnooze {
        thread: ThreadId,
        presets: Vec<SnoozePreset>,
    },
    OpenMenu {
        thread: ThreadId,
        at: [f32; 2],
        presets: Vec<SnoozePreset>,
        /// True for a row in the search results (upstream `handleSearchResultContextMenu`).
        from_search: bool,
    },
    Close,
    SetSubmenu(Option<Submenu>),
    StartRename {
        thread: ThreadId,
        title: String,
    },
    CommitRename {
        title: String,
    },
    CancelRename,
    AskDelete {
        thread: ThreadId,
    },
    AnswerDelete {
        confirm: bool,
    },
    Pick(Action),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Send(Intent),
}

impl Event {
    /// Row modes a drag suppresses: no hover controls, menu, rename or delete prompt opens
    /// while the pointer is carrying a card (upstream's dnd-kit sensor owns the pointer).
    pub fn ignored_while_dragging(&self) -> bool {
        matches!(
            self,
            Event::Hover { .. }
                | Event::OpenSnooze { .. }
                | Event::OpenMenu { .. }
                | Event::StartRename { .. }
                | Event::AskDelete { .. }
        )
    }
}

/// The thread a menu-like state belongs to, if any.
fn state_thread(state: &State) -> Option<&ThreadId> {
    match state {
        State::Hover { thread }
        | State::SnoozeMenu { thread, .. }
        | State::Menu { thread, .. }
        | State::Renaming { thread, .. }
        | State::ConfirmDelete { thread } => Some(thread),
        State::Idle => None,
    }
}

fn intent_for(action: Action, thread: &ThreadId) -> Intent {
    match action {
        Action::Pin => Intent::PinThread {
            thread: thread.clone(),
            order_key: None,
        },
        Action::Unpin => Intent::UnpinThread(thread.clone()),
        Action::Settle => Intent::SettleThread(thread.clone()),
        Action::Unsettle => Intent::UnsettleThread(thread.clone()),
        Action::Snooze(until_ms) => Intent::SnoozeThread {
            thread: thread.clone(),
            until_ms,
        },
        Action::Unsnooze => Intent::UnsnoozeThread(thread.clone()),
        Action::RegenerateTitle => Intent::RegenerateThreadTitle(thread.clone()),
        Action::MarkUnread => Intent::MarkThreadUnread(thread.clone()),
        Action::CopyPath => Intent::CopyThreadPath(thread.clone()),
        Action::CopyBranch => Intent::CopyThreadBranch(thread.clone()),
        Action::CopyThread => Intent::CopyThreadReference(thread.clone()),
        Action::CopyThreadId => Intent::CopyThreadId(thread.clone()),
        Action::Archive => Intent::ArchiveThread(thread.clone()),
    }
}

/// The one transition: moves `state` and returns the intents it asks the shell to send.
pub fn step(state: &mut State, event: Event) -> Effects<Effect> {
    match event {
        Event::Hover { thread, inside } => {
            if inside {
                if matches!(state, State::Idle | State::Hover { .. }) {
                    *state = State::Hover { thread };
                }
            } else if matches!(state, State::Hover { thread: hovered } if hovered == &thread) {
                *state = State::Idle;
            }
            Effects::none()
        }
        Event::OpenSnooze { thread, presets } => {
            if !matches!(state, State::Renaming { .. } | State::ConfirmDelete { .. }) {
                *state = State::SnoozeMenu { thread, presets };
            }
            Effects::none()
        }
        Event::OpenMenu {
            thread,
            at,
            presets,
            from_search,
        } => {
            if !matches!(state, State::Renaming { .. } | State::ConfirmDelete { .. }) {
                *state = State::Menu {
                    thread,
                    at,
                    submenu: None,
                    presets,
                    from_search,
                };
            }
            Effects::none()
        }
        Event::Close => {
            if matches!(
                state,
                State::Hover { .. } | State::SnoozeMenu { .. } | State::Menu { .. }
            ) {
                *state = State::Idle;
            }
            Effects::none()
        }
        Event::SetSubmenu(submenu) => {
            if let State::Menu { submenu: open, .. } = state {
                *open = submenu;
            }
            Effects::none()
        }
        Event::StartRename { thread, title } => {
            if matches!(state, State::ConfirmDelete { .. }) {
                return Effects::none();
            }
            let mut edit = TextEdit::new(title.clone());
            edit.set_selection(0, edit.text.len());
            edit.focused = true;
            *state = State::Renaming {
                thread,
                edit,
                original: title,
            };
            Effects::none()
        }
        Event::CommitRename { title } => {
            let State::Renaming {
                thread, original, ..
            } = state
            else {
                return Effects::none();
            };
            let (thread, original) = (thread.clone(), original.clone());
            *state = State::Idle;
            let title = title.trim();
            if title.is_empty() || title == original {
                return Effects::none();
            }
            Effects::one(Effect::Send(Intent::RenameThread {
                thread,
                title: title.to_owned(),
            }))
        }
        Event::CancelRename => {
            if matches!(state, State::Renaming { .. }) {
                *state = State::Idle;
            }
            Effects::none()
        }
        Event::AskDelete { thread } => {
            if !matches!(state, State::Renaming { .. } | State::ConfirmDelete { .. }) {
                *state = State::ConfirmDelete { thread };
            }
            Effects::none()
        }
        Event::AnswerDelete { confirm } => {
            let State::ConfirmDelete { thread } = state else {
                return Effects::none();
            };
            let thread = thread.clone();
            *state = State::Idle;
            if confirm {
                Effects::one(Effect::Send(Intent::DeleteThread(thread)))
            } else {
                Effects::none()
            }
        }
        Event::Pick(action) => {
            let Some(thread) = state_thread(state).cloned() else {
                return Effects::none();
            };
            *state = State::Idle;
            Effects::one(Effect::Send(intent_for(action, &thread)))
        }
    }
}

/// Steps the slot's state machine and sends the intents it returns. A drag owns the pointer:
/// hover changes and menus wait until it ends.
pub fn apply(s: &mut AppState, event: Event) {
    let effects = {
        let st = s.slots.get_mut::<SidebarState>();
        if st.drag.is_gesture() && event.ignored_while_dragging() {
            return;
        }
        step(&mut st.actions, event)
    };
    for effect in effects {
        match effect {
            Effect::Send(intent) => s.send(intent),
        }
    }
}

/// The snooze presets a menu opened now shows.
pub fn snooze_presets(s: &AppState) -> Vec<SnoozePreset> {
    t3_kernel::resolve_snooze_presets(s.model.now_ms, &s.model.local_zone)
}

/// Whether the thread's hover controls are showing: the pointer is on its row, or one of its
/// menus is open. Mirrors upstream's `group-any-hover` plus `snoozeMenuOpen`.
pub fn controls_visible(s: &AppState, thread: &ThreadId) -> bool {
    let Some(state) = s.slots.get::<SidebarState>() else {
        return false;
    };
    match &state.actions {
        State::Hover { thread: hovered }
        | State::SnoozeMenu {
            thread: hovered, ..
        }
        | State::Menu {
            thread: hovered, ..
        } => hovered == thread,
        _ => false,
    }
}

/// The text edit of the thread's open inline rename, if any.
pub fn rename_edit<'a>(s: &'a AppState, thread: &ThreadId) -> Option<&'a TextEdit> {
    let state = &s.slots.get::<SidebarState>()?.actions;
    match state {
        State::Renaming {
            thread: renaming,
            edit,
            ..
        } if renaming == thread => Some(edit),
        _ => None,
    }
}

/// The title a rename started from is held inside the state's `original` field.
pub fn rename_active(s: &AppState, thread: &ThreadId) -> bool {
    let Some(state) = s.slots.get::<SidebarState>() else {
        return false;
    };
    matches!(
        &state.actions,
        State::Renaming {
            thread: renaming,
            ..
        } if renaming == thread
    )
}

/// The row's state, for scenes and the menu view.
pub fn state(s: &AppState) -> State {
    s.slots
        .get::<SidebarState>()
        .map(|st| st.actions.clone())
        .unwrap_or_default()
}

/// Starts a rename from the current title, as F2, a double press and the menu do.
pub fn start_rename(s: &mut AppState, thread: &Thread) {
    apply(
        s,
        Event::StartRename {
            thread: thread.id.clone(),
            title: thread.title.clone(),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(id: &str) -> ThreadId {
        ThreadId(id.into())
    }

    #[test]
    fn hover_shows_controls_and_leaving_closes_them() {
        let mut state = State::default();
        step(
            &mut state,
            Event::Hover {
                thread: thread("a"),
                inside: true,
            },
        );
        assert_eq!(
            state,
            State::Hover {
                thread: thread("a")
            }
        );
        // Moving between rows swaps which row is hovered.
        step(
            &mut state,
            Event::Hover {
                thread: thread("b"),
                inside: true,
            },
        );
        assert_eq!(
            state,
            State::Hover {
                thread: thread("b")
            }
        );
        step(
            &mut state,
            Event::Hover {
                thread: thread("a"),
                inside: false,
            },
        );
        assert_eq!(
            state,
            State::Hover {
                thread: thread("b")
            }
        );
        step(
            &mut state,
            Event::Hover {
                thread: thread("b"),
                inside: false,
            },
        );
        assert_eq!(state, State::Idle);
    }

    #[test]
    fn an_open_menu_ignores_hover_changes_until_it_closes() {
        let mut state = State::default();
        step(
            &mut state,
            Event::OpenMenu {
                thread: thread("a"),
                at: [10.0, 20.0],
                presets: vec![],
                from_search: false,
            },
        );
        step(
            &mut state,
            Event::Hover {
                thread: thread("a"),
                inside: false,
            },
        );
        assert!(matches!(state, State::Menu { .. }));
        step(&mut state, Event::Close);
        assert_eq!(state, State::Idle);
    }

    #[test]
    fn search_result_menus_remember_they_have_no_rename_editor() {
        let mut state = State::default();
        step(
            &mut state,
            Event::OpenMenu {
                thread: thread("a"),
                at: [10.0, 20.0],
                presets: vec![],
                from_search: true,
            },
        );
        assert!(matches!(
            state,
            State::Menu {
                from_search: true,
                ..
            }
        ));
    }

    #[test]
    fn picking_an_action_sends_its_intent_and_closes_the_menu() {
        let mut state = State::Menu {
            thread: thread("a"),
            at: [0.0, 0.0],
            submenu: None,
            presets: vec![],
            from_search: false,
        };
        let effects = step(&mut state, Event::Pick(Action::Snooze(1_000)));
        assert_eq!(state, State::Idle);
        assert_eq!(
            effects.into_iter().collect::<Vec<_>>(),
            [Effect::Send(Intent::SnoozeThread {
                thread: thread("a"),
                until_ms: 1_000
            })]
        );
    }

    #[test]
    fn rename_commits_a_changed_title_and_ignores_empty_or_unchanged_ones() {
        let mut state = State::default();
        step(
            &mut state,
            Event::StartRename {
                thread: thread("a"),
                title: "Old".into(),
            },
        );
        let State::Renaming { edit, .. } = &state else {
            panic!("rename started");
        };
        assert_eq!(edit.text, "Old");
        assert_eq!(
            (edit.anchor, edit.focus),
            (0, 3),
            "the title starts selected"
        );
        let effects = step(
            &mut state,
            Event::CommitRename {
                title: "  New  ".into(),
            },
        );
        assert_eq!(
            effects.into_iter().collect::<Vec<_>>(),
            [Effect::Send(Intent::RenameThread {
                thread: thread("a"),
                title: "New".into()
            })]
        );

        for unchanged in ["Old", "   "] {
            let mut state = State::default();
            step(
                &mut state,
                Event::StartRename {
                    thread: thread("a"),
                    title: "Old".into(),
                },
            );
            let effects = step(
                &mut state,
                Event::CommitRename {
                    title: unchanged.into(),
                },
            );
            assert!(effects.is_empty());
            assert_eq!(state, State::Idle);
        }
    }

    #[test]
    fn escape_cancels_the_rename_without_sending() {
        let mut state = State::default();
        step(
            &mut state,
            Event::StartRename {
                thread: thread("a"),
                title: "Old".into(),
            },
        );
        step(&mut state, Event::CancelRename);
        assert_eq!(state, State::Idle);
    }

    #[test]
    fn delete_waits_for_confirmation() {
        let mut state = State::Menu {
            thread: thread("a"),
            at: [0.0, 0.0],
            submenu: None,
            presets: vec![],
            from_search: false,
        };
        step(
            &mut state,
            Event::AskDelete {
                thread: thread("a"),
            },
        );
        assert_eq!(
            state,
            State::ConfirmDelete {
                thread: thread("a")
            }
        );
        let effects = step(&mut state, Event::AnswerDelete { confirm: false });
        assert!(effects.is_empty());
        assert_eq!(state, State::Idle);

        step(
            &mut state,
            Event::AskDelete {
                thread: thread("a"),
            },
        );
        let effects = step(&mut state, Event::AnswerDelete { confirm: true });
        assert_eq!(
            effects.into_iter().collect::<Vec<_>>(),
            [Effect::Send(Intent::DeleteThread(thread("a")))]
        );
    }

    #[test]
    fn a_stale_dialog_answer_changes_nothing() {
        let mut state = State::Idle;
        let effects = step(&mut state, Event::AnswerDelete { confirm: true });
        assert!(effects.is_empty());
        assert_eq!(state, State::Idle);
    }

    #[test]
    fn a_drag_suppresses_hover_and_menus_but_not_closing() {
        for event in [
            Event::Hover {
                thread: thread("a"),
                inside: true,
            },
            Event::OpenSnooze {
                thread: thread("a"),
                presets: vec![],
            },
            Event::OpenMenu {
                thread: thread("a"),
                at: [0.0, 0.0],
                presets: vec![],
                from_search: false,
            },
            Event::StartRename {
                thread: thread("a"),
                title: "Old".into(),
            },
            Event::AskDelete {
                thread: thread("a"),
            },
        ] {
            assert!(event.ignored_while_dragging(), "{event:?}");
        }
        assert!(!Event::Close.ignored_while_dragging());
    }
}
