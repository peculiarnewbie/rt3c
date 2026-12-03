//! The Keybindings page body. Upstream at `UPSTREAM`:
//! `apps/web/src/components/settings/KeybindingsSettings.tsx` (`KeybindingsSettingsPanel`,
//! `KeybindingsSearchInput`, `KeybindingsGroups`, `KeybindingSettingsRow`, `KeybindingPill` and
//! `KeybindingRowWhen`) and the shared settings layout in `settingsLayout.tsx`.
//!
//! This is the read-only list a new user sees: the search field over the grouped default
//! bindings, each row showing its command label, its chord and the `when` condition. Adding a
//! binding, recording a chord, source badges, conflicts and the `keybindings.json` actions are
//! out of scope for this card, so the two toolbar buttons rest disabled.

use rune::{El, Key, TextEdit, col, icon, row, text};
use t3_kernel::AppState;
use t3_ui::primitives::input::{AddonAlign, SEARCH_ICON, input_group};
use t3_ui::primitives::kbd::kbd_group;
use t3_ui::primitives::settings::{self, SectionVariant};
use t3_ui::{Palette, palette, type_scale};

use crate::{KeybindingsState, icons, logic};

pub fn view(s: &AppState) -> El {
    let p = palette(s.dark);
    let empty = TextEdit::default();
    let search = s
        .slots
        .get::<KeybindingsState>()
        .map_or(&empty, |state| &state.search);
    let filtered = logic::filter_rows(logic::catalog(), &search.text);

    // Upstream's `SettingsPageContainer` also draws `SettingsScopeSentence` ("Applying settings
    // for … across …") above the sections; t3-kernel has no environment scope yet.
    let mut children = vec![toolbar_section(&p, search)];
    let groups = logic::group_rows(filtered.iter().copied());
    if groups.is_empty() {
        children.push(no_results(&p));
    } else {
        for group in groups {
            let mut section = settings::section(
                &p,
                &format!("settings-keybindings/{}", group.id),
                group.title,
            );
            for binding in group.rows {
                section = section.child(binding_row(&p, binding));
            }
            children.push(section.build());
        }
    }
    // TODO(t3-ui): `settings::page` spaces sections 24 pt apart; upstream's container uses
    // `gap-8` (32 pt) at this SHA.
    settings::page("settings-keybindings", children)
}

/// `SettingsSection` around the search field and the two action buttons (`headerAction` is the
/// browser notice upstream; this is the native app).
fn toolbar_section(p: &Palette, search: &TextEdit) -> El {
    settings::section(p, "settings-keybindings/toolbar", "Keybindings")
        .child(toolbar(p, search))
        .build()
}

/// `flex flex-wrap items-center gap-2 px-3 py-3 sm:px-4`.
fn toolbar(p: &Palette, search: &TextEdit) -> El {
    let field = input_group(p, search)
        .placeholder("Search keybindings")
        .label("Search keybindings")
        .addon(
            AddonAlign::InlineStart,
            icon(&SEARCH_ICON, 14.0).color(p.muted_fg).a11y_hidden(),
        )
        .on_edit(|s: &mut AppState| &mut s.slots.get_mut::<KeybindingsState>().search)
        .on_key(
            |s: &mut AppState, event: &rune::KeyEvent, tx: &mut rune::Tx| {
                // `isBareEscape`: clear the query, or leave the field when it is already empty.
                let bare = event.key == Key::Escape
                    && !event.mods.shift
                    && !event.mods.alt
                    && !event.mods.ctrl
                    && !event.mods.cmd;
                if !bare {
                    return false;
                }
                let state = s.slots.get_mut::<KeybindingsState>();
                if state.search.text.is_empty() {
                    tx.blur();
                } else {
                    state.search = TextEdit::default();
                }
                true
            },
        )
        .build()
        .grow(1.0)
        .min_w(0.0);

    row()
        .key("settings-keybindings/toolbar/row")
        .w_full()
        .px(16.0)
        .py(12.0)
        .gap(8.0)
        .flex_wrap()
        .items_center()
        .child(field)
        .child(outline_button(p, "Add keybinding", Some(&icons::PLUS)))
        .child(outline_icon_button(
            p,
            "Open keybindings.json",
            &icons::FILE_JSON,
        ))
}

/// The borderless-but-outlined toolbar button. Upstream's `Button variant="outline"`: 32 pt tall,
/// `rounded-lg border border-input bg-background px-3 text-sm font-medium`, disabled at 64%.
/// `t3_ui::primitives::button` has no outline variant yet.
// TODO(t3-ui): a `Button` outline variant.
fn outline_button(p: &Palette, label: &str, leading: Option<&'static rune::Icon>) -> El {
    let mut button = row()
        .key(format!("settings-keybindings/toolbar/{label}"))
        .role("button")
        .label(label)
        .disabled(true)
        .h(32.0)
        .px(11.0)
        .gap(6.0)
        .center_y()
        .radius(8.0)
        .fill(p.bg)
        .border(1.0, p.input)
        .border_layout()
        .opacity(0.64);
    if let Some(leading) = leading {
        button = button.child(icon(leading, 16.0).color(p.fg));
    }
    button.child(text(label).font(type_scale::SM_MEDIUM).color(p.fg))
}

/// `Button variant="outline" size="icon"`: a 32 pt square for the file action.
fn outline_icon_button(p: &Palette, label: &str, glyph: &'static rune::Icon) -> El {
    row()
        .key(format!("settings-keybindings/toolbar/{label}"))
        .role("button")
        .label(label)
        .disabled(true)
        .size(32.0, 32.0)
        .center()
        .radius(8.0)
        .fill(p.bg)
        .border(1.0, p.input)
        .border_layout()
        .opacity(0.64)
        .child(icon(glyph, 16.0).color(p.fg))
}

/// One `KeybindingSettingsRow`: the command label over its `When` clause, with the chord at the
/// end. Upstream's description is a small "When" caption beside the mono condition; the shared
/// row primitive takes plain description text, so the clause is one muted line here.
fn binding_row(p: &Palette, binding: &logic::Row) -> El {
    let condition = if binding.when.is_empty() {
        "Always".to_owned()
    } else {
        binding.when.clone()
    };
    settings::settings_row(
        p,
        &format!(
            "settings-keybindings/row/{}",
            binding.id.replace('\u{0}', "/")
        ),
        logic::command_label(binding.command),
    )
    .description(format!("When {condition}"))
    .control(chord(p, binding))
    .build()
}

/// `KeybindingPill`: the `KbdGroup` of a resolved chord, with `mod` as Ctrl on this platform.
fn chord(p: &Palette, binding: &logic::Row) -> El {
    let parts = logic::format_shortcut_parts(&binding.shortcut, false);
    let labels: Vec<&str> = parts.iter().map(String::as_str).collect();
    kbd_group(p, &labels)
}

/// `SettingsGroup` with the no-match message: `px-4 py-12 text-center text-sm`.
fn no_results(p: &Palette) -> El {
    settings::group(
        p,
        "settings-keybindings/no-results",
        SectionVariant::Grouped,
        vec![
            col()
                .key("settings-keybindings/no-results/message")
                .w_full()
                .px(16.0)
                .py(48.0)
                .center()
                .child(
                    text("No keybindings match your search.")
                        .font(type_scale::SM)
                        .color(p.muted_fg),
                ),
        ],
    )
}
