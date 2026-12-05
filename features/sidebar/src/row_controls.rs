//! The controls a thread row shows under the pointer. Upstream `SnoozeMenuButton` and the
//! settle/un-settle/wake buttons in `apps/web/src/components/sidebar/SidebarThreadRow.tsx`
//! (T3 Code 23edd5bf83): a 12 pt lucide clock, then a 12 pt "Settle" with its check, or on the
//! Snoozed and Settled shelves the matching undo/wake icon alone. They sit in the row's status
//! slot, replacing the time while the pointer is on the card.

use rune::{El, icon, row, text};
use t3_kernel::{AppState, SnoozePreset, Thread, ThreadId};
use t3_ui::primitives::menu::{Menu, MenuItem};
use t3_ui::{Palette, type_scale};

use crate::actions::{self, Action, Event};
use crate::icons;

/// The snooze trigger's key, so the popup drawn at the window root can hang from it.
pub fn snooze_key(thread: &ThreadId) -> String {
    format!("sidebar/thread/{}/snooze", thread.0)
}

fn settle_key(thread: &ThreadId) -> String {
    format!("sidebar/thread/{}/settle", thread.0)
}

fn unsettle_key(thread: &ThreadId) -> String {
    format!("sidebar/thread/{}/unsettle", thread.0)
}

fn wake_key(thread: &ThreadId) -> String {
    format!("sidebar/thread/{}/wake", thread.0)
}

/// `text-muted-foreground hover:text-foreground`: the row's controls brighten under the pointer.
fn ink(p: &Palette) -> rune::Color {
    p.muted_fg
}

fn hover_ink(p: &Palette) -> rune::Color {
    p.sidebar_fg
}

fn control_button(key: String, label: &str, p: &Palette) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .h(20.0)
        .px(6.0)
        .center_y()
        .hover_group()
        .focus_ring(2.0, -2.0, p.ring)
}

/// `SnoozeMenuButton`: the clock trigger, and while open its preset menu (drawn by the overlay
/// feature because the sidebar's scroll viewport would clip it).
pub fn snooze_button(s: &AppState, p: &Palette, thread: &Thread) -> El {
    let id = thread.id.clone();
    let open = matches!(
        actions::state(s),
        actions::State::SnoozeMenu { thread: open, .. } if open == id
    );
    control_button(snooze_key(&id), "Snooze thread", p)
        .gap(2.0)
        .expanded(open)
        .child(
            icon(&icons::CLOCK, 12.0)
                .color(ink(p))
                .group_color(hover_ink(p)),
        )
        .on_press(move |s: &mut AppState| {
            let presets = actions::snooze_presets(s);
            actions::apply(
                s,
                Event::OpenSnooze {
                    thread: id.clone(),
                    presets,
                },
            );
        })
}

/// The card's check-and-"Settle" control.
fn settle_button(p: &Palette, thread: &Thread) -> El {
    let id = thread.id.clone();
    control_button(settle_key(&id), "Settle thread", p)
        .gap(4.0)
        // `-mr-1`: the settle control reaches one point past the status slot's edge.
        .mr(-4.0)
        .child(
            icon(&icons::CHECK, 14.0)
                .color(ink(p))
                .group_color(hover_ink(p)),
        )
        .child(
            text("Settle")
                .font(type_scale::XS)
                .color(ink(p))
                .group_color(hover_ink(p)),
        )
        .on_press(move |s: &mut AppState| actions::apply(s, Event::Pick(Action::Settle)))
}

/// The settled row's undo control.
fn unsettle_button(p: &Palette, thread: &Thread) -> El {
    let id = thread.id.clone();
    control_button(unsettle_key(&id), "Un-settle thread", p)
        .mr(-4.0)
        .child(
            icon(&icons::UNDO_2, 14.0)
                .color(ink(p))
                .group_color(hover_ink(p)),
        )
        .on_press(move |s: &mut AppState| actions::apply(s, Event::Pick(Action::Unsettle)))
}

/// The snoozed row's "Wake thread now" control.
fn wake_button(p: &Palette, thread: &Thread) -> El {
    let id = thread.id.clone();
    control_button(wake_key(&id), "Wake thread now", p)
        .mr(-4.0)
        .child(
            icon(&icons::ALARM_CLOCK_OFF, 12.0)
                .color(ink(p))
                .group_color(hover_ink(p)),
        )
        .on_press(move |s: &mut AppState| actions::apply(s, Event::Pick(Action::Unsnooze)))
}

/// The card's hover controls: snooze when the thread can be snoozed now, then Settle.
pub fn card_controls(s: &AppState, p: &Palette, thread: &Thread) -> El {
    let mut controls = row().h(20.0).center_y();
    if t3_kernel::can_snooze(thread) {
        controls = controls.child(snooze_button(s, p, thread));
    }
    controls.child(settle_button(p, thread))
}

/// The Settled row's hover control.
pub fn settled_controls(p: &Palette, thread: &Thread) -> El {
    row().h(24.0).center_y().child(unsettle_button(p, thread))
}

/// The Snoozed row's hover control.
pub fn snoozed_controls(p: &Palette, thread: &Thread) -> El {
    row().h(24.0).center_y().child(wake_button(p, thread))
}

/// The open snooze menu, for the window-root overlay. Hangs under the button's trailing edge
/// (`MenuPopup side="bottom" align="end"`).
pub fn snooze_menu(p: &Palette, thread: &ThreadId, presets: &[SnoozePreset]) -> Option<El> {
    let mut menu: Menu<AppState> = Menu::new("sidebar/snooze-menu")
        .anchor(snooze_key(thread))
        .open(true)
        .align(rune::Align::End)
        .on_close(|s: &mut AppState| actions::apply(s, Event::Close));
    for preset in presets {
        let id = preset.id.clone();
        let shown = presets.to_vec();
        let mut item =
            MenuItem::new(preset.label.clone()).key(format!("sidebar/snooze-menu/{}", preset.id));
        if !preset.when_label.is_empty() {
            item = item.detail(preset.when_label.clone());
        }
        menu = menu.item(item.on_select(
            move |s: &mut AppState| match t3_kernel::pick_snooze_preset(
                &shown,
                &id,
                s.model.now_ms,
                &s.model.local_zone,
            ) {
                Some(preset) => {
                    actions::apply(s, Event::Pick(Action::Snooze(preset.snoozed_until_ms)))
                }
                None => actions::apply(s, Event::Close),
            },
        ));
    }
    menu.popup(p)
}
