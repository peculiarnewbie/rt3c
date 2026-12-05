//! The inline thread title editor. Upstream `ThreadRenameInput` in
//! `apps/web/src/components/sidebar/SidebarThreadRow.tsx` (T3 Code 23edd5bf83): mounted only
//! while renaming, so each edit starts from the current title with all of it selected. Enter
//! commits, Escape cancels, and moving focus away commits too. A commit is trimmed and ignored
//! when empty or unchanged (upstream warns "Thread title cannot be empty"; there is no toast
//! intent here, so an empty title simply keeps the old one).

use rune::{El, Key, KeyEvent, TextEdit, text_input};
use t3_kernel::{AppState, Thread};
use t3_ui::{Palette, type_scale};

use crate::SidebarState;
use crate::actions::{self, Event};

/// The field key, so snapshots and scripts can address it.
pub fn key(thread: &t3_kernel::ThreadId) -> String {
    format!("sidebar/thread/{}/rename", thread.0)
}

/// The field's current text, read before a key transition changes the state.
fn current_text(s: &AppState) -> String {
    match actions::state(s) {
        actions::State::Renaming { edit, .. } => edit.text.clone(),
        _ => String::new(),
    }
}

/// The thread whose rename field is mounted.
fn renaming_thread(s: &AppState) -> t3_kernel::ThreadId {
    match actions::state(s) {
        actions::State::Renaming { thread, .. } => thread,
        _ => t3_kernel::ThreadId(String::new()),
    }
}

/// The state's live text edit, for `.on_edit`.
fn edit_mut(s: &mut AppState) -> &mut TextEdit {
    match &mut s.slots.get_mut::<SidebarState>().actions {
        actions::State::Renaming { edit, .. } => edit,
        _ => unreachable!("the rename field only draws while its thread is renaming"),
    }
}

/// The editor for `thread`, which is in `State::Renaming`.
pub fn input(s: &AppState, p: &Palette, thread: &Thread) -> El {
    let Some(current) = actions::rename_edit(s, &thread.id) else {
        unreachable!("input is only built while the thread is renaming");
    };
    text_input(current, type_scale::SM_MEDIUM)
        .key(key(&thread.id))
        // The field takes the title line's place: 20 pt on the card (`h-5`).
        .single_line()
        .autofocus()
        .grow(1.0)
        .min_w(48.0)
        .h(20.0)
        .px(4.0)
        .radius(4.0)
        .fill(p.card)
        .color(p.fg)
        .caret_color(p.fg)
        // TODO(t3-ui): --selection (the web's text selection tint); Rune's default selection
        // highlight stands in.
        .border(1.0, p.input)
        .focus_within_ring(1.0, -1.0, p.fg)
        .label("Thread title")
        .on_edit(edit_mut)
        .on_input_key(|s: &mut AppState, event: &KeyEvent, _| match event.key {
            Key::Enter => {
                let title = current_text(s);
                actions::apply(s, Event::CommitRename { title });
                true
            }
            Key::Escape => {
                actions::apply(s, Event::CancelRename);
                true
            }
            _ => false,
        })
        .on_focus_change(|s: &mut AppState, focused, _| {
            if !focused {
                let thread = renaming_thread(s);
                if actions::rename_active(s, &thread) {
                    let title = current_text(s);
                    actions::apply(s, Event::CommitRename { title });
                }
            }
        })
}
