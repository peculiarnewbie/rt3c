//! The picker's trigger: upstream `ProviderModelPicker.tsx`'s `PopoverTrigger` and
//! `ComposerControl` at `UPSTREAM`, placed in the composer footer by `ComposerControlsBar.tsx`.
//!
//! The trigger is a 28 pt composer control (`h-7 px-2 gap-1.5 rounded-[--control-radius]`,
//! `font-medium`, `text-foreground/80`, `hover:bg-accent`). It shows the active provider's mark
//! and the model's trigger name (its short name when it has one), an "Unavailable" badge when
//! the selected model cannot run, and stays filled while the popup is open.

use rune::{Color, El, row, text};
use t3_kernel::{AppState, ThreadId};
use t3_ui::palette::over;
use t3_ui::primitives::badge::{BadgeVariant, badge};
use t3_ui::{palette, type_scale};

use super::{State, icons, rows};

/// The trigger's anchor key; the popup hangs from it.
pub const ANCHOR: &str = "composer/model-picker-trigger";

pub fn trigger(s: &AppState, thread: &ThreadId) -> El {
    let p = palette(s.dark);
    let surface = crate::surface(&p);
    // `hover:bg-accent` / `data-popup-open:bg-accent`, flattened onto the composer's glass.
    let accent = over(surface, p.fg, 0.04);
    let open = s.slots.get::<State>().is_some_and(|state| state.is_open());
    let selected = s.model.selected_model(Some(thread));
    let name = selected
        .map(|(_, model)| model.trigger_name())
        .unwrap_or_else(|| "Choose model".into());
    let unavailable = selected.is_some_and(|(_, model)| model.unavailable);
    let mut label = selected
        .map(|(_, model)| model.display_name())
        .unwrap_or_else(|| "Choose model".into());
    if unavailable {
        label.push_str(" (Unavailable)");
    }
    let ink = if open { p.fg } else { over(surface, p.fg, 0.8) };
    let id = thread.clone();
    let tab = rows::default_tab(s, &id);
    let mut trigger = row()
        .key(ANCHOR)
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .h(28.0)
        .min_w(52.0)
        .max_w(280.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(8.0)
        .shrink()
        .fill(if open { accent } else { Color::TRANSPARENT })
        .hover_fill(accent)
        .hover_group()
        .on_press(move |s: &mut AppState| {
            let state = s.slots.get_mut::<State>();
            if state.is_open() {
                state.close();
            } else {
                state.show(tab.clone());
            }
        });
    if let Some((provider, _)) = selected {
        trigger = trigger.child(icons::provider_mark(
            &provider.driver,
            &provider.display_name,
            16.0,
            provider.show_instance_badge,
            p.input,
            p.muted_fg,
            &p,
        ));
    }
    trigger = trigger.child(
        text(name)
            .key("composer/model-picker-label")
            .font(type_scale::SM_MEDIUM.lh(20.0))
            .color(ink)
            .group_color(p.fg)
            .max_w(224.0)
            .truncate(),
    );
    if unavailable {
        // `Badge variant="outline" size="sm"`; t3-ui's badge is the default size.
        // TODO(t3-ui): badge `size="sm"` (16 pt tall, 10 pt text).
        trigger = trigger.child(badge(&p, "Unavailable", BadgeVariant::Outline));
    }
    trigger
}
