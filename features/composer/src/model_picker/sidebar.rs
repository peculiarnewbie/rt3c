//! The picker's provider rail: upstream `apps/web/src/components/chat/ModelPickerSidebar.tsx`
//! at `UPSTREAM`.
//!
//! A 44 pt column (`w-11`), `bg-muted/30`, 4 pt padding and 4 pt gaps. Favorites leads, then a
//! divider, then one 36 pt square button per enabled provider (`aspect-square rounded-md`,
//! `hover:bg-foreground/10`). The selected tab gets a 3 × 20 pt `bg-primary` bar at the column's
//! trailing edge. A provider the picker cannot use is dimmed to 50% and explains why in its
//! tooltip.

use rune::{Color, Cursor, El, col, el, row};
use t3_kernel::{AppState, PickerTab, ProviderInstance};
use t3_ui::{Palette, palette};

use super::icons;
use super::state::{Open, State};

/// `w-11`.
const WIDTH: f32 = 44.0;
/// `aspect-square` inside the 8 pt horizontal padding.
const ITEM: f32 = 36.0;
/// `gap-1`.
const GAP: f32 = 4.0;
/// `p-1`.
const PAD: f32 = 4.0;
// Upstream hides the rail's scrollbar (`[&::-webkit-scrollbar]:hidden`); the fixture's four
// providers fit, so this rail does not scroll yet.

/// The picker's search field key, for returning focus after a rail pick.
pub const SEARCH_KEY: &str = "composer/model-picker-search";

pub fn sidebar(s: &AppState, open: &Open) -> El {
    let p = palette(s.dark);
    // `bg-muted/30`, and `hover:bg-foreground/10` on its items.
    let background = p.model_picker.rail;
    let hover = p.model_picker.rail_hover;
    let providers: Vec<&ProviderInstance> = s
        .model
        .providers
        .iter()
        .filter(|provider| provider.enabled)
        .collect();
    let selected = match &open.tab {
        PickerTab::Favorites => Some(0),
        PickerTab::Provider(id) => providers
            .iter()
            .position(|provider| &provider.id == id)
            .map(|index| index + 1),
    };
    let mut rail = col()
        .key("composer/model-picker-sidebar")
        .role("toolbar")
        .label("Providers")
        .w(WIDTH)
        .h_full()
        .shrink()
        .fill(background);
    let mut content = col()
        .key("composer/model-picker-sidebar-content")
        .w_full()
        .min_h(0.0)
        .padding(PAD)
        .gap(GAP);
    // `data-model-picker-selected-indicator`: `right-1 h-5 w-0.75 rounded-full bg-primary`.
    // Favorites is index 0; the divider after it shifts the provider rows down by 5 pt.
    if let Some(index) = selected {
        let top = PAD
            + index as f32 * (ITEM + GAP)
            + if index > 0 { 1.0 + GAP } else { 0.0 }
            + (ITEM - 20.0) / 2.0;
        content = content.child(
            el().key("composer/model-picker-selected-indicator")
                .size(3.0, 20.0)
                .radius(1.5)
                .fill(p.primary)
                .pin(None, Some(top), Some(4.0), None)
                .a11y_hidden(),
        );
    }
    content = content.child(favorites_item(open.tab == PickerTab::Favorites, &p, hover));
    content = content.child(
        el().key("composer/model-picker-sidebar-divider")
            .w_full()
            .h(1.0)
            .fill(p.model_picker.rail_divider)
            .a11y_hidden(),
    );
    for provider in &providers {
        let selected = open.tab == PickerTab::Provider(provider.id.clone());
        content = content.child(provider_item(provider, selected, &p, hover));
    }
    rail = rail.child(content);
    rail
}

fn favorites_item(selected: bool, p: &Palette, hover: Color) -> El {
    row()
        .key("composer/model-picker-tab/favorites")
        .role("button")
        .label("Favorites")
        .checked(selected)
        .focusable(true)
        .size(ITEM, ITEM)
        .center()
        .radius(6.0)
        .cursor(Cursor::Pointer)
        .hover_fill(hover)
        .focus_fill(hover)
        .on_press_tx(move |s: &mut AppState, tx: &mut rune::Tx| {
            if let Some(open) = s.slots.get_mut::<State>().open_mut() {
                open.tab = PickerTab::Favorites;
                open.highlighted = None;
            }
            tx.focus(SEARCH_KEY, false);
        })
        .child(icons::rail_star(p, 20.0))
}

fn provider_item(provider: &ProviderInstance, selected: bool, p: &Palette, hover: Color) -> El {
    let reason = provider.unavailable_reason();
    let disabled = !provider.ready;
    let mut button = row()
        .key(format!("composer/model-picker-tab/{}", provider.id.0))
        .role("button")
        .label(if disabled {
            reason.clone()
        } else {
            provider.display_name.clone()
        })
        .checked(selected)
        .size(ITEM, ITEM)
        .center()
        .radius(6.0);
    if disabled {
        // `disabled:opacity-50 cursor-not-allowed`; the reason is the tooltip.
        button = button
            .opacity(0.5)
            .cursor(Cursor::NotAllowed)
            .help(reason)
            .focusable(false);
    } else {
        let id = provider.id.clone();
        button = button
            .focusable(true)
            .cursor(Cursor::Pointer)
            .hover_fill(hover)
            .focus_fill(hover)
            .on_press_tx(move |s: &mut AppState, tx: &mut rune::Tx| {
                if let Some(open) = s.slots.get_mut::<State>().open_mut() {
                    open.tab = PickerTab::Provider(id.clone());
                    open.highlighted = None;
                }
                tx.focus(SEARCH_KEY, false);
            });
    }
    button.child(icons::provider_mark(
        &provider.driver,
        &provider.display_name,
        20.0,
        provider.show_instance_badge,
        p.bg,
        p.fg,
        p,
    ))
}
