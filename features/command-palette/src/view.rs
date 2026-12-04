//! The command palette dialog. Upstream: `apps/web/src/components/CommandPalette.tsx`,
//! `CommandPaletteContent.tsx`, `CommandPaletteResults.tsx` and `ui/command.tsx` at
//! T3 Code 23edd5bf83.
//!
//! Geometry: a 576 pt (`max-w-xl`) glass popup, top-anchored a quarter of the window down
//! (`CommandDialogViewport`, via [`DialogPlacement::Top`]), at most 420 pt tall (`max-h-105`).
//! Because the placement reserves that height, filtering the list never moves the top edge.
//! Inside, a 34 pt search field with 6 pt above and below, the scrolled result list (`max-h`
//! the remaining 334 pt), and a 40 pt footer. The list holds every row of every group in one
//! virtual list; rows are 32 pt tall, or 48 pt with the second (description) line.

use rune::{
    Color, Cx, El, GrowthSpec, Key, ScrollSpec, TextStyle, col, el, icon, row, text, text_input,
};
use t3_kernel::{AppState, View};
use t3_ui::primitives::dialog::{self, DialogOptions, DialogPlacement};
use t3_ui::primitives::kbd::{KbdVariant, kbd};
use t3_ui::{Palette, palette, type_scale};

use crate::filter::{
    Row, RowKind, build_rows, move_highlight, row_key_for_item_value, run_effective, visible_groups,
};
use crate::icons;
use crate::logic::{Group, Item, ItemKind, PaletteState, RowIcon, placeholder, pop_view};

/// Upstream `max-w-xl`: 36 rem.
const MAX_WIDTH: f32 = 576.0;
/// Upstream `max-h-105`: 26.25 rem.
const MAX_HEIGHT: f32 = 420.0;
/// Search field: a 34 pt input with 6 pt of padding either side.
const INPUT_HEIGHT: f32 = 34.0;
const INPUT_PAD: f32 = 6.0;
/// Footer: 20 pt keys with 10 pt either side.
const FOOTER_HEIGHT: f32 = 40.0;
/// The popup's 1 pt border on each side is inside its max height.
const BORDER: f32 = 2.0;
/// The list takes what is left of the popup's cap.
const LIST_MAX_HEIGHT: f32 = MAX_HEIGHT - BORDER - (INPUT_HEIGHT + INPUT_PAD * 2.0) - FOOTER_HEIGHT;
/// Upstream's virtual row estimate.
const ROW_ESTIMATE: f32 = 40.0;

/// `--secondary-label`: the shortcut chips on the right of a row.
fn secondary(p: &Palette) -> Color {
    // TODO(t3-ui): --secondary-label (#8f8f8f dark, muted-foreground light).
    p.muted_fg
}

fn tnum(style: TextStyle) -> TextStyle {
    TextStyle {
        features: "'tnum' 1",
        ..style
    }
}

pub fn view(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    if !crate::logic::is_open(s) {
        return None;
    }
    let p = palette(s.dark);
    let state = s.slots.get::<PaletteState>()?;
    let groups = visible_groups(s);
    let is_actions_only = state.query_text().starts_with('>');
    let body = palette_body(state, &p, &groups, is_actions_only);

    Some(dialog::layer(
        &p,
        &DialogOptions::new("palette", "Command palette")
            .placement(DialogPlacement::Top)
            .max_width(MAX_WIDTH)
            .max_height(MAX_HEIGHT)
            .show_close_button(false),
        crate::filter::dismiss,
        body,
    ))
}

fn palette_body(state: &PaletteState, p: &Palette, groups: &[Group], is_actions_only: bool) -> El {
    let (rows, _, _) = build_rows(groups);
    let highlighted = state.highlighted.clone().or_else(|| {
        groups
            .iter()
            .flat_map(|group| &group.items)
            .find(|item| !item.disabled)
            .map(|item| item.value.clone())
    });
    col()
        .key("palette")
        .w_full()
        .min_h(0.0)
        .child(input_row(state, p))
        .child(list_panel(
            p,
            &rows,
            highlighted.as_deref(),
            is_actions_only,
        ))
        .child(footer(p, state.view().is_some()))
}

fn input_row(state: &PaletteState, p: &Palette) -> El {
    let submenu = state.view().is_some();
    let mut field = row()
        .key("palette/input-row")
        .w_full()
        .h(INPUT_HEIGHT + INPUT_PAD * 2.0)
        .px(8.0)
        .py(INPUT_PAD)
        .gap(8.0)
        .center_y();
    field = if submenu {
        field.child(back_button(p))
    } else {
        field.child(
            icon(&icons::SEARCH, 16.0)
                .key("palette/search-icon")
                // TODO(t3-ui): --icon-muted (muted-foreground).
                .color(p.muted_fg),
        )
    };
    field.child(search_input(state, p))
}

fn search_input(state: &PaletteState, p: &Palette) -> El {
    text_input(&state.query, type_scale::SM)
        .key("palette/input")
        .label("Command palette search")
        .grow(1.0)
        .min_w(0.0)
        .single_line()
        .placeholder(placeholder(state.view()), p.muted_fg)
        .caret_color(p.fg)
        .color(p.fg)
        .autofocus()
        .on_edit(|s: &mut AppState| &mut s.slots.get_mut::<PaletteState>().query)
        .on_input_change(|s: &mut AppState, _tx| {
            s.slots.get_mut::<PaletteState>().highlighted = None;
        })
        .on_input_key(
            |s: &mut AppState, event: &rune::KeyEvent, tx: &mut rune::Tx| {
                handle_input_key(s, event, tx)
            },
        )
}

fn handle_input_key(s: &mut AppState, event: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    if event.mods.cmd || event.mods.ctrl || event.mods.alt || event.mods.shift {
        return false;
    }
    let submenu = s
        .slots
        .get::<PaletteState>()
        .is_some_and(|state| state.view().is_some());
    let empty = s
        .slots
        .get::<PaletteState>()
        .is_none_or(|state| state.query_text().is_empty());
    match event.key {
        Key::Escape if submenu => {
            let state = s.slots.get_mut::<PaletteState>();
            pop_view(state);
            true
        }
        Key::Backspace if submenu && empty => {
            let state = s.slots.get_mut::<PaletteState>();
            pop_view(state);
            true
        }
        Key::Down | Key::Up => {
            let groups = visible_groups(s);
            let current = s
                .slots
                .get::<PaletteState>()
                .and_then(|state| state.highlighted.clone());
            let step = if event.key == Key::Down { 1 } else { -1 };
            if let Some((value, _)) = move_highlight(&groups, current.as_deref(), step) {
                let rows = build_rows(&groups).0;
                if let Some(key) = row_key_for_item_value(&rows, &value) {
                    tx.scroll_into_view(key);
                }
                s.slots.get_mut::<PaletteState>().highlighted = Some(value);
                return true;
            }
            false
        }
        Key::Enter => {
            let groups = visible_groups(s);
            let current = s
                .slots
                .get::<PaletteState>()
                .and_then(|state| state.highlighted.clone());
            run_effective(s, &groups, current.as_deref())
        }
        _ => false,
    }
}

fn back_button(p: &Palette) -> El {
    row()
        .key("palette/back")
        .role("button")
        .label("Back")
        .help("Back")
        .focusable(true)
        .size(16.0, 16.0)
        .center()
        .radius(4.0)
        .hover_fill(p.accent)
        .focus_ring(2.0, -2.0, p.primary)
        .cursor(rune::Cursor::Pointer)
        .preserve_focus_on_press(true)
        .on_press_tx(|s: &mut AppState, tx: &mut rune::Tx| {
            let state = s.slots.get_mut::<PaletteState>();
            pop_view(state);
            tx.focus("palette/input", false);
        })
        .child(icon(&icons::ARROW_LEFT, 16.0).color(p.muted_fg))
}

fn list_panel(p: &Palette, rows: &[Row], highlighted: Option<&str>, is_actions_only: bool) -> El {
    if rows.is_empty() {
        let message = if is_actions_only {
            "No matching actions."
        } else {
            "No matching commands, projects, or threads."
        };
        return col().key("palette/panel").w_full().min_h(0.0).child(
            col()
                .key("palette/empty")
                .w_full()
                .py(40.0)
                .center()
                .child(text(message).font(type_scale::SM).color(p.muted_fg)),
        );
    }

    let entries = rows.to_vec();
    let keys = entries.clone();
    let selectable = entries
        .iter()
        .filter(|row| matches!(&row.kind, RowKind::Item { item, .. } if !item.disabled))
        .count();
    let list = col()
        .key("palette/list")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            entries.len(),
            ROW_ESTIMATE,
            move |_: &AppState, index| keys[index].key.clone().into(),
            {
                let p = *p;
                let highlighted = highlighted.map(str::to_owned);
                move |_: &AppState, index| {
                    row_view(&p, &highlighted, entries[index].clone(), selectable)
                }
            },
        );

    col()
        .key("palette/panel")
        .w_full()
        .min_h(0.0)
        .max_h(LIST_MAX_HEIGHT)
        .child(
            col()
                .key("palette/scroll")
                .role("listbox")
                .label("Command palette results")
                .w_full()
                .min_h(0.0)
                .max_h(LIST_MAX_HEIGHT)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(24.0)
                .child(
                    col()
                        .key("palette/list-inset")
                        .w_full()
                        .px(8.0)
                        .py(8.0)
                        .child(list),
                ),
        )
}

fn row_view(p: &Palette, highlighted: &Option<String>, row: Row, selectable: usize) -> El {
    match row.kind {
        RowKind::Label { label, first } => col()
            .key(row.key)
            .w_full()
            .px(8.0)
            .pb(6.0)
            .pt(if first { 6.0 } else { 12.0 })
            .child(
                text(label)
                    .font(type_scale::XS_MEDIUM)
                    // Group labels are plain text and do not select.
                    .color(p.muted_fg),
            ),
        RowKind::Item { item, item_index } => item_row(
            p,
            highlighted.as_deref(),
            row.key,
            item,
            item_index,
            selectable,
        ),
    }
}

fn item_row(
    p: &Palette,
    highlighted: Option<&str>,
    key: String,
    item: Item,
    item_index: Option<usize>,
    selectable: usize,
) -> El {
    let active = highlighted == Some(item.value.as_str());
    let runnable = item.kind == ItemKind::Action;
    let mut row_el = row()
        .key(key)
        .role("option")
        .label(item.title.clone())
        .w_full()
        .min_h(28.0)
        .px(8.0)
        .py(6.0)
        .gap(8.0)
        .radius(8.0)
        .cursor(rune::Cursor::Pointer)
        .preserve_focus_on_press(true)
        .fill(if active { p.accent } else { Color::TRANSPARENT });
    if let Some(index) = item_index {
        row_el = row_el.position_in_set(index + 1, selectable);
    } else {
        row_el = row_el.disabled(true);
    }
    row_el = row_el.child(row_content(p, &item));
    if item.disabled {
        row_el = row_el.opacity(0.64);
    } else if runnable || item.kind == ItemKind::Submenu {
        let item_for_press = item.clone();
        row_el = row_el
            .on_press(move |s: &mut AppState| crate::logic::execute(s, item_for_press.clone()));
    }
    row_el
}

fn row_content(p: &Palette, item: &Item) -> El {
    let mut content = row().grow(1.0).min_w(0.0).gap(8.0).center_y();
    if let Some(mark) = icon_for(item.icon) {
        content = content.child(
            el().key("palette/row-icon")
                .size(16.0, 20.0)
                .center()
                .child(icon(mark, 16.0).color(p.muted_fg)),
        );
    }
    let mut lines = col().grow(1.0).min_w(0.0).gap(2.0);
    lines = lines.child(title_line(p, item));
    if let Some(description) = &item.description {
        lines = lines.child(
            text(description.clone())
                .key("palette/row-description")
                .font(type_scale::XS)
                // `text-muted-foreground/70`.
                .color(p.muted_fg)
                .opacity(0.7)
                .truncate(),
        );
    }
    content = content.child(lines);
    if let Some(timestamp) = &item.timestamp {
        content = content.child(
            el().min_w(48.0).h(20.0).justify_end().center_y().child(
                text(timestamp.clone())
                    .font(tnum(type_scale::XS))
                    .color(p.muted_fg)
                    .opacity(0.7),
            ),
        );
    }
    if let Some(shortcut) = &item.shortcut {
        content = content.child(
            text(shortcut.clone())
                .key("palette/row-shortcut")
                .font(type_scale::XS_MEDIUM.tracking(1.2))
                .color(secondary(p)),
        );
    }
    if item.kind == ItemKind::Submenu {
        content = content.child(
            icon(&icons::CHEVRON_RIGHT, 16.0)
                .key("palette/row-chevron")
                .color(p.muted_fg)
                .opacity(0.7),
        );
    }
    content
}

fn title_line(p: &Palette, item: &Item) -> El {
    let mut line = row().w_full().min_w(0.0).center_y();
    if let Some(emphasis) = item
        .title_emphasis
        .as_deref()
        .filter(|emphasis| !emphasis.is_empty() && item.title.ends_with(emphasis))
    {
        let prefix = &item.title[..item.title.len() - emphasis.len()];
        line = line.child(text(prefix.to_owned()).font(type_scale::SM).color(p.fg));
        line = line.child(
            text(emphasis.to_owned())
                // `font-semibold` on the project name.
                .font(type_scale::TITLE)
                .color(p.fg)
                .truncate(),
        );
    } else {
        line = line.child(
            text(item.title.clone())
                .key("palette/row-title")
                .font(type_scale::SM)
                .color(p.fg)
                .truncate(),
        );
    }
    line
}

fn icon_for(icon: RowIcon) -> Option<&'static rune::Icon> {
    match icon {
        RowIcon::None => None,
        RowIcon::Message => Some(&icons::MESSAGE),
        RowIcon::SquarePen => Some(&icons::SQUARE_PEN),
        RowIcon::FileSearch => Some(&icons::FILE_SEARCH),
        RowIcon::TextSearch => Some(&icons::TEXT_SEARCH),
        RowIcon::FolderPlus => Some(&icons::FOLDER_PLUS),
        RowIcon::Folder => Some(&icons::FOLDER),
        RowIcon::Settings => Some(&icons::SETTINGS),
        RowIcon::Chart => Some(&icons::CHART),
        RowIcon::Monitor => Some(&icons::MONITOR),
        RowIcon::Plug => Some(&icons::PLUG),
        RowIcon::Rotate => Some(&icons::ROTATE),
    }
}

fn footer(p: &Palette, submenu: bool) -> El {
    let hint = |label: &str| {
        text(label.to_owned())
            .font(type_scale::SM_MEDIUM)
            .color(p.muted_fg)
    };
    let mut left = row()
        .key("palette/footer-hints")
        .min_w(0.0)
        .flex_wrap()
        .gap(12.0)
        .items_center()
        .child(
            row()
                .gap(4.0)
                .center_y()
                .child(kbd(p, "↑", KbdVariant::Default))
                .child(kbd(p, "↓", KbdVariant::Default))
                .child(hint("Navigate")),
        );
    if submenu {
        left = left.child(
            row()
                .gap(4.0)
                .center_y()
                .child(kbd(p, "Backspace", KbdVariant::Default))
                .child(hint("Back")),
        );
    }
    left = left.child(
        row()
            .gap(4.0)
            .center_y()
            .child(kbd(p, "Esc", KbdVariant::Default))
            .child(hint("Close")),
    );

    row()
        .key("palette/footer")
        .w_full()
        .h(FOOTER_HEIGHT)
        .px(16.0)
        .py(10.0)
        .gap(8.0)
        .items_center()
        .justify_between()
        // `border-t border-foreground/[0.07] bg-foreground/[0.025]`, inside the popup's radius.
        // TODO(t3-ui): the footer's foreground tints; border and muted are the closest tokens.
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
        .border_layout()
        .fill(p.muted)
        .corners([0.0, 0.0, 15.0, 15.0])
        .child(left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::{PaletteState, ViewKind, open, push_view};
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    use t3_kernel::ThreadId;

    fn test_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
        view(s, cx).unwrap_or_else(|| col().key("test-root").w_full().h_full())
    }

    fn settle(rt: &mut Runtime<AppState>) {
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
    }

    fn press(rt: &mut Runtime<AppState>, key: Key) {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        settle(rt);
    }

    fn palette() -> AppState {
        let mut s = AppState {
            model: t3_kernel::fixture::sample_model(),
            ..AppState::default()
        };
        s.model.now_ms = t3_kernel::fixture::NOW_MS;
        open(&mut s);
        s
    }

    #[test]
    fn enter_on_a_thread_selects_it_and_closes_the_palette() {
        let mut s = palette();
        s.slots.get_mut::<PaletteState>().set_query("flaky");
        let mut rt = Runtime::new(s, test_view, (1280.0, 800.0), Env::new(true, 1.0));
        settle(&mut rt);
        press(&mut rt, Key::Enter);
        assert!(
            rt.state
                .intents
                .contains(&t3_kernel::Intent::SelectThread(ThreadId("t-1".into()))),
            "Enter asks to open the highlighted thread: {:?}",
            rt.state.intents
        );
        assert!(!rt.state.slots.get::<PaletteState>().expect("state").open);
    }

    #[test]
    fn arrow_keys_move_the_highlight_before_enter_runs_it() {
        let mut s = palette();
        s.slots.get_mut::<PaletteState>().set_query("new thread");
        let mut rt = Runtime::new(s, test_view, (1280.0, 800.0), Env::new(true, 1.0));
        settle(&mut rt);
        // The first row ("New thread in acme-web") is the auto-highlight; Down moves to the
        // submenu row, which Enter pushes.
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        let state = rt.state.slots.get::<PaletteState>().expect("state");
        assert_eq!(state.view(), Some(ViewKind::NewThreadIn));
        assert!(state.open);
    }

    #[test]
    fn typing_filters_and_enter_opens_the_first_match() {
        let mut rt = Runtime::new(palette(), test_view, (1280.0, 800.0), Env::new(true, 1.0));
        settle(&mut rt);
        for letter in "flaky".chars() {
            press(&mut rt, Key::Text(letter.to_string()));
        }
        assert_eq!(
            rt.state
                .slots
                .get::<PaletteState>()
                .expect("state")
                .query_text(),
            "flaky"
        );
        press(&mut rt, Key::Enter);
        assert!(
            rt.state
                .intents
                .contains(&t3_kernel::Intent::SelectThread(ThreadId("t-1".into()))),
            "Enter opens the typed match: {:?}",
            rt.state.intents
        );
    }

    #[test]
    fn arrow_keys_walk_past_the_actions_and_reach_a_recent_thread() {
        let mut rt = Runtime::new(palette(), test_view, (1280.0, 800.0), Env::new(true, 1.0));
        settle(&mut rt);
        // Twelve action rows, then Recent Threads starts with t-4.
        for _ in 0..12 {
            press(&mut rt, Key::Down);
        }
        press(&mut rt, Key::Enter);
        assert!(
            rt.state
                .intents
                .contains(&t3_kernel::Intent::SelectThread(ThreadId("t-4".into()))),
            "Enter opens the highlighted recent thread: {:?}",
            rt.state.intents
        );
    }

    #[test]
    fn escape_steps_back_out_of_a_submenu_before_closing() {
        let mut s = palette();
        push_view(s.slots.get_mut::<PaletteState>(), ViewKind::NewThreadIn);
        let mut rt = Runtime::new(s, test_view, (1280.0, 800.0), Env::new(true, 1.0));
        settle(&mut rt);
        press(&mut rt, Key::Escape);
        let state = rt.state.slots.get::<PaletteState>().expect("state");
        assert_eq!(state.view(), None);
        assert!(state.open, "the first Escape only steps back");
        press(&mut rt, Key::Escape);
        assert!(!rt.state.slots.get::<PaletteState>().expect("state").open);
    }

    #[test]
    fn backspace_on_an_empty_submenu_query_steps_back() {
        let mut s = palette();
        push_view(s.slots.get_mut::<PaletteState>(), ViewKind::NewThreadIn);
        let mut rt = Runtime::new(s, test_view, (1280.0, 800.0), Env::new(true, 1.0));
        settle(&mut rt);
        press(&mut rt, Key::Backspace);
        let state = rt.state.slots.get::<PaletteState>().expect("state");
        assert_eq!(state.view(), None);
        assert!(state.open);
    }
}
