//! The `ui-gallery` story for `apps/web/src/components/ui/menu.tsx` (T3 Code 23edd5bf83).
//!
//! Three anchored, open popups: an appearance menu with the search field, radio rows, a
//! separator, checkboxes and a switch; a thread-actions menu with icons, shortcuts, a disabled
//! row, a submenu trigger and a destructive row; and a compact menu with a detail, ghost rows,
//! icon checks and a touch row.

use crate::{Palette, type_scale};
use rune::{Align, El, Icon, col, icon, row, text};

use super::rows::{CheckboxVariant, ItemDensity, ItemVariant, MenuEntry, MenuItem, menu_search_input};
use super::surface::Menu;

type StoryItem = MenuItem<()>;
type StoryEntry = MenuEntry<()>;

fn item(label: &str) -> StoryItem {
    MenuItem::new(label)
}

fn story_trigger(p: &Palette, label: &str) -> El {
    row().role("button").label(label).focusable(true).h(28.0).px(8.0).gap(6.0)
        .center_y().radius(6.0).hover_fill(p.accent)
        .child(text(label).font(type_scale::XS_MEDIUM).color(p.fg))
        .child(icon(&CHEVRON_DOWN, 14.0).color(p.muted_fg).opacity(0.8))
}

/// The gallery story: an open checkbox/radio/switch menu with the search field, a thread-actions
/// menu with icons, shortcuts, a disabled row, a submenu trigger and a destructive row, and a
/// compact menu with a detail, ghost, icon-check and touch rows.
pub fn story(p: &Palette) -> El {
    let views = Menu::<()>::new("gallery-menu-view")
        .trigger(story_trigger(p, "Appearance")).open(true).align(Align::Start).min_width(200.0)
        .custom(menu_search_input(p, text("Filter actions…").font(type_scale::SM).color(p.muted_fg)))
        .group_label("Theme")
        .item(item("System").radio(true).radio_indicator(true))
        .item(item("Light").radio(false))
        .item(item("Dark").radio(false))
        .separator()
        .item(item("Show timestamps").checkbox(true))
        .item(item("Play sounds").checkbox(true).checkbox_variant(CheckboxVariant::Switch))
        .build(p);

    let thread = Menu::<()>::new("gallery-menu-thread")
        .trigger(story_trigger(p, "Thread")).open(true).align(Align::Start).min_width(200.0)
        .item(item("Rename").icon(&PENCIL).shortcut("⌘R"))
        .item(item("Duplicate").icon(&COPY).shortcut("⌘D"))
        .item(item("Archive").icon(&ARCHIVE).disabled(true))
        .separator()
        .group_label("Move to project")
        .item(item("Apollo").submenu(vec![
            StoryEntry::Item(item("Apollo").radio(true).radio_indicator(true)),
            StoryEntry::Item(item("Borealis").radio(false)),
            StoryEntry::Item(item("Cassini").radio(false)),
        ], false))
        .separator()
        .item(item("Always on top").inset(true))
        .item(item("Delete thread").icon(&TRASH).shortcut("⌫").variant(ItemVariant::Destructive))
        .build(p);

    let actions = Menu::<()>::new("gallery-menu-actions")
        .trigger(story_trigger(p, "Actions")).open(true).align(Align::Start).min_width(200.0)
        .item(item("Open in editor").shortcut("⌘O"))
        .item(item("Copy link").detail("Just now"))
        .item(item("Compact rows").checkbox(true).checkbox_variant(CheckboxVariant::Icon))
        .item(item("Show previews").checkbox(false).checkbox_variant(CheckboxVariant::Icon))
        .separator()
        .group_label_inset("On this device")
        .item(item("Customize…").variant(ItemVariant::Ghost))
        .item(item("Touch row").density(ItemDensity::Touch).detail("40 pt"))
        .build(p);

    // Three anchored popups share a row of triggers; the tall box keeps the gallery's following
    // sections below the open menus without clipping them.
    row().w_full().h(310.0).gap(16.0).items_start()
        .child(col().w(200.0).child(views))
        .child(col().w(200.0).child(thread))
        .child(col().w(200.0).child(actions))
}

// Lucide `chevron-down`, the menu trigger affordance.
static CHEVRON_DOWN: Icon = Icon { name: "menu-chevron-down", view: 24.0, body: r#"<path d="m6 9 6 6 6-6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"# };

// Lucide `pencil`, `copy`, `archive` and `trash`, the story's leading icons.
static PENCIL: Icon = Icon { name: "menu-story-pencil", view: 24.0, body: r#"<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="m15 5 4 4" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/>"# };

static COPY: Icon = Icon { name: "menu-story-copy", view: 24.0, body: r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/>"# };

static ARCHIVE: Icon = Icon { name: "menu-story-archive", view: 24.0, body: r#"<rect width="20" height="5" x="2" y="3" rx="1" stroke="currentColor" stroke-width="2" fill="none"/><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/><path d="M10 12h4" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/>"# };

static TRASH: Icon = Icon { name: "menu-story-trash", view: 24.0, body: r#"<path d="M3 6h18" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/>"# };
