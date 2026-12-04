//! Ported from upstream `apps/web/src/components/ui/menu.tsx` (T3 Code 23edd5bf83).
//!
//! A controlled dropdown: `Menu::new(key).trigger(el).open(s.menu_open)`. `on_close` makes the
//! open popup modal, closes it on Escape or an outside press, and returns focus to the trigger;
//! pressing a plain row runs its handler and closes too.
//!
//! The popup is `dropdown-glass`: rounded 8, a 10% foreground border, the web's
//! `0 16px 40px -18px` shadow, a 4 pt padded scroll viewport, and rows that are 28 pt high with
//! a 4 pt radius. A row highlights with `--accent` under the pointer or arrow keys; Up/Down wrap
//! through a `menu` focus group, Home/End jump to its ends, Return presses, and Escape dismisses.
//!
//! The glass fill, its shadow and the destructive ink come from the palette (`dropdown_glass`,
//! `shadow_menu`, `destructive_fg`). Rune has no backdrop filter on this surface yet, so the
//! fill is the flattened glass without the blur.
//!
//! The implementation is split under this directory: `rows` builds items and the small row
//! helpers, `surface` builds the anchored popup, `story` is the gallery scene, `state` is the
//! keyboard highlight model its tests pin, and `tests` drives the real popup with key events.

mod rows;
mod story;
mod surface;
pub mod state;

pub use rows::{
    CheckboxVariant, ItemDensity, ItemVariant, MenuEntry, MenuItem, menu_group_label,
    menu_item_detail, menu_search_input, menu_separator, menu_shortcut,
};
pub use story::story;
pub use surface::{Menu, MenuWidth};

#[cfg(test)]
mod tests;
