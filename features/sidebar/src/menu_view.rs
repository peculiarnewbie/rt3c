//! The thread's context menu and the delete confirmation, drawn over the whole window so the
//! sidebar's scroll viewport cannot clip them. Upstream `apps/web/src/components/Sidebar.tsx`'s
//! `handleThreadContextMenu` and `case "delete"` (T3 Code 23edd5bf83), with the rows from
//! [`crate::thread_menu`] and the menu primitive from `t3_ui`.

use rune::{Align, El, Side, col, el};
use t3_kernel::{AppState, SnoozePreset, Thread};
use t3_ui::Palette;
use t3_ui::primitives::dialog::{
    DialogOptions, FooterVariant, alert_description, alert_footer, alert_header, alert_layer, title,
};
use t3_ui::primitives::menu::{ItemVariant, Menu, MenuEntry, MenuItem as MenuRow, MenuWidth};
use t3_ui::primitives::{ButtonVariant, button};

use crate::actions::{self, Action, Event, State, Submenu};
use crate::row_controls;
use crate::thread_menu::{ItemId, MenuItem, ThreadActionMenuState, build_thread_action_menu};

/// The zero-size element at the right-click point that the context menu hangs from.
pub const CONTEXT_ANCHOR: &str = "sidebar/context-menu-anchor";

/// What to draw at the window root for the current row mode, if anything.
pub fn view(s: &AppState) -> Option<El> {
    let p = t3_ui::palette(s.dark);
    match actions::state(s) {
        State::SnoozeMenu { thread, presets } => row_controls::snooze_menu(&p, &thread, &presets),
        State::Menu {
            thread,
            at,
            submenu,
            presets,
            from_search,
        } => {
            let thread = s.model.thread(&thread)?;
            Some(context_menu(
                s,
                &p,
                thread,
                at,
                submenu,
                &presets,
                from_search,
            ))
        }
        State::ConfirmDelete { thread } => {
            let thread = s.model.thread(&thread)?;
            Some(delete_dialog(&p, thread))
        }
        _ => None,
    }
}

/// The menu row for a supported action. Submenu triggers open on hover or Right, as upstream's
/// `MenuSubTrigger`.
fn menu_row(
    item: &MenuItem,
    thread: &Thread,
    submenu: Option<Submenu>,
    presets: &[SnoozePreset],
) -> MenuRow<AppState> {
    let mut row = MenuRow::new(item.label.clone())
        .key(format!("sidebar/context-menu/{}", item.label))
        .disabled(item.disabled);
    if let Some(icon) = item.icon {
        row = row.icon(icon);
    }
    if item.destructive {
        row = row.variant(ItemVariant::Destructive);
    }
    if let Some(detail) = &item.detail {
        row = row.detail(detail.clone());
    }
    match &item.id {
        ItemId::Copy | ItemId::Snooze => {
            let kind = if item.id == ItemId::Copy {
                Submenu::Copy
            } else {
                Submenu::Snooze
            };
            let children = item
                .children
                .iter()
                .map(|child| MenuEntry::Item(menu_row(child, thread, None, presets)))
                .collect();
            row.submenu(children, submenu == Some(kind)).on_submenu(
                move |s: &mut AppState, open: bool| {
                    actions::apply(s, Event::SetSubmenu(open.then_some(kind)));
                },
            )
        }
        ItemId::Rename => {
            let thread_id = thread.id.clone();
            let title = thread.title.clone();
            row.on_select(move |s: &mut AppState| {
                actions::apply(
                    s,
                    Event::StartRename {
                        thread: thread_id.clone(),
                        title: title.clone(),
                    },
                );
            })
        }
        ItemId::Delete => {
            let thread_id = thread.id.clone();
            row.on_select(move |s: &mut AppState| {
                actions::apply(
                    s,
                    Event::AskDelete {
                        thread: thread_id.clone(),
                    },
                );
            })
        }
        ItemId::SnoozePreset(id) => {
            let id = id.clone();
            let presets = presets.to_vec();
            row.on_select(move |s: &mut AppState| {
                match t3_kernel::pick_snooze_preset(
                    &presets,
                    &id,
                    s.model.now_ms,
                    &s.model.local_zone,
                ) {
                    Some(preset) => {
                        actions::apply(s, Event::Pick(Action::Snooze(preset.snoozed_until_ms)))
                    }
                    // A set time that passed while the menu was open snoozes nothing (upstream
                    // also warns with a toast; there is no toast intent here yet).
                    None => actions::apply(s, Event::Close),
                }
            })
        }
        other => {
            let action = action_for(other);
            row.on_select(move |s: &mut AppState| {
                if let Some(action) = action.clone() {
                    actions::apply(s, Event::Pick(action));
                }
            })
        }
    }
}

/// The leaf action an id sends, if it has one.
fn action_for(id: &ItemId) -> Option<Action> {
    Some(match id {
        ItemId::Pin => Action::Pin,
        ItemId::Unpin => Action::Unpin,
        ItemId::Settle => Action::Settle,
        ItemId::Unsettle => Action::Unsettle,
        ItemId::SnoozePreset(_) => return None,
        ItemId::Unsnooze => Action::Unsnooze,
        ItemId::RegenerateTitle => Action::RegenerateTitle,
        ItemId::MarkUnread => Action::MarkUnread,
        ItemId::CopyPath => Action::CopyPath,
        ItemId::CopyBranch => Action::CopyBranch,
        ItemId::CopyThread => Action::CopyThread,
        ItemId::CopyThreadId => Action::CopyThreadId,
        ItemId::Archive => Action::Archive,
        ItemId::Rename | ItemId::Delete | ItemId::Snooze | ItemId::Copy => return None,
    })
}

fn context_menu(
    s: &AppState,
    p: &Palette,
    thread: &Thread,
    at: [f32; 2],
    submenu: Option<Submenu>,
    presets: &[SnoozePreset],
    from_search: bool,
) -> El {
    let mut state = ThreadActionMenuState::for_thread(thread, s.model.now_ms, presets.to_vec());
    // Search results have no inline title editor, so upstream disables rename there.
    state.can_rename = !from_search;
    let mut menu: Menu<AppState> = Menu::new("sidebar/context-menu")
        .anchor(CONTEXT_ANCHOR)
        .open(true)
        .side(Side::Bottom)
        .align(Align::Start)
        .side_offset(0.0)
        .width(MenuWidth::Default)
        .on_close(|s: &mut AppState| actions::apply(s, Event::Close));
    for item in build_thread_action_menu(&state) {
        if item.separator_before {
            menu = menu.separator();
        }
        menu = menu.item(menu_row(&item, thread, submenu, presets));
    }
    let anchor = el()
        .key(CONTEXT_ANCHOR)
        .absolute(at[0], at[1])
        .size(0.0, 0.0)
        .a11y_hidden();
    let layer = el()
        .key("sidebar/context-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(anchor);
    match menu.popup(p) {
        Some(popup) => layer.child(popup.focus_return(format!("sidebar/thread/{}", thread.id.0))),
        None => layer,
    }
}

/// Upstream's `api.dialogs.confirm` text, in the alert dialog primitive:
/// `Delete thread "<title>"?` then `This permanently clears conversation history for this thread.`
fn delete_dialog(p: &Palette, thread: &Thread) -> El {
    let heading = format!("Delete thread \"{}\"?", thread.title);
    let options =
        DialogOptions::new("sidebar/delete-confirm", heading.clone()).show_close_button(false);
    let body = col()
        .child(
            alert_header("sidebar/delete-confirm/header")
                .child(title(p, heading))
                .child(alert_description(
                    "sidebar/delete-confirm/description",
                    p,
                    "This permanently clears conversation history for this thread.",
                )),
        )
        .child(alert_footer(
            "sidebar/delete-confirm/footer",
            p,
            FooterVariant::Default,
            [
                button(p, "Cancel", ButtonVariant::Secondary)
                    .key("sidebar/delete-confirm/cancel")
                    .autofocus()
                    .on_press(|s: &mut AppState| {
                        actions::apply(s, Event::AnswerDelete { confirm: false })
                    }),
                button(p, "Delete", ButtonVariant::Destructive)
                    .key("sidebar/delete-confirm/delete")
                    .on_press(|s: &mut AppState| {
                        actions::apply(s, Event::AnswerDelete { confirm: true })
                    }),
            ],
        ));
    alert_layer(
        p,
        &options,
        |s: &mut AppState| actions::apply(s, Event::AnswerDelete { confirm: false }),
        body,
    )
}
