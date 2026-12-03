//! The picker popup: upstream `apps/web/src/components/chat/ModelPickerContent.tsx` (the search
//! field, list and empty state) and `ModelListRow.tsx` (one model's row) at `UPSTREAM`.
//!
//! The popup is the web's `dropdown-glass` card at `max-w-90` (360 pt), as tall as the tallest
//! provider tab (up to `max-h-86.5`, 346 pt), opening above the composer trigger and aligned to
//! its trailing edge (`popupAlign="end"`). Inside: the 44 pt provider rail, then the list column
//! on `bg-muted/40` with a `pl-2 pr-px py-1.5` scrolled list. Rows are at least 28 pt high (32
//! with the star button) and separated by 2 pt; the list virtualises.
//!
//! Out of scope for this card: the docked effort column and its footer, provider setup notices,
//! sub-provider headings, keyboard jump labels and multi-select. The lock to the thread's
//! provider (and the disabled rail entries it would add) has no kernel field yet.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{
    Align, Color, Cursor, El, GrowthSpec, Key, KeyEvent, ScrollSpec, Shadow, Side, Tx, col, el,
    icon, row, text, text_input,
};
use t3_kernel::{AppState, Intent, ModelSelection, PickerTab, ThreadId, picker_list};
use t3_ui::palette::over;
use t3_ui::primitives::badge::{BadgeVariant, badge};
use t3_ui::primitives::input::SEARCH_ICON;
use t3_ui::{Palette, palette, type_scale};

use super::icons;
use super::rows::{self, ModelItem, Row};
use super::sidebar;
use super::state::{Open, State};
use super::trigger;

/// `max-w-90`: 22.5 rem.
const WIDTH: f32 = 360.0;
/// `max-h-86.5`: 21.625 rem.
const MAX_HEIGHT: f32 = 346.0;
/// Search field and list padding, in spacing units (upstream `LIST_CHROME_UNITS`).
const LIST_CHROME_UNITS: f32 = 15.5;
/// Upstream's rendered row height, in spacing units: 32 pt.
const ROW_UNITS: f32 = 8.0;
/// `h-0.5` between rows, in spacing units: 2 pt.
const SEPARATOR_UNITS: f32 = 0.5;
/// `MODEL_LIST_ESTIMATED_ITEM_SIZE`.
const ROW_ESTIMATE: f32 = 32.0;
/// `ComboboxItem`'s `min-h-7`.
const ROW_HEIGHT: f32 = 28.0;
/// The row separator's `h-0.5`.
const SEPARATOR_HEIGHT: f32 = 2.0;
/// `text-sm leading-snug`.
const ROW_TEXT: rune::TextStyle = type_scale::SM.lh(19.25);
/// Search input's `h-6.5`.
const SEARCH_HEIGHT: f32 = 26.0;

/// The open popup, or `None` while closed.
pub fn popup(s: &AppState, thread: &ThreadId) -> Option<El> {
    let open = s.slots.get::<State>()?.open()?;
    let p = palette(s.dark);
    let entries = rows::rows(s, thread, open);
    Some(
        col()
            .key("composer/model-picker-popup")
            .role("dialog")
            .label("Choose model")
            .w(WIDTH)
            .h(popup_height(s))
            .radius(8.0)
            .fill(p.popover)
            .border(1.0, over(p.popover, p.fg, 0.10))
            .box_shadow(popup_shadow())
            .modal_tx(true, |s: &mut AppState, _tx: &mut Tx| {
                s.slots.get_mut::<State>().close()
            })
            .on_escape(|s: &mut AppState, _tx: &mut Tx| s.slots.get_mut::<State>().close())
            .focus_return(trigger::ANCHOR)
            .anchored_fit(trigger::ANCHOR, Side::Top, Align::End, 4.0)
            .anchored_round()
            .child(content(s, thread, open, entries, &p)),
    )
}

/// `dropdown-glass`: an opaque `--popover` (the web's no-backdrop-filter fallback) with a 10%
/// foreground rim and upstream's `0 16px 40px -18px` shadow.
// TODO(t3-ui): the glass popover fill and the dark 80% shadow; this matches the menu primitive.
fn popup_shadow() -> Shadow {
    Shadow {
        x: 0.0,
        y: 16.0,
        blur: 40.0,
        spread: -18.0,
        color: Color::BLACK.alpha(0.55),
        inset: false,
    }
}

/// The popup's height: the tallest provider tab's rows plus its chrome, capped at `max-h-86.5`.
/// Upstream fixes this so switching tabs never resizes the popup and moves the rail under the
/// cursor; a search keeps the same height.
fn popup_height(s: &AppState) -> f32 {
    let units = |models: usize, legacy: usize| {
        // The Legacy toggle is one more row; its models count only while expanded, which the
        // upstream tallest-tab measure also ignores.
        let rows = models + usize::from(legacy > 0);
        if rows == 0 {
            return 0.0;
        }
        rows as f32 * ROW_UNITS + (rows - 1) as f32 * SEPARATOR_UNITS
    };
    let mut tallest: f32 = 0.0;
    for provider in s.model.providers.iter().filter(|provider| provider.enabled) {
        let list = picker_list(
            &s.model.providers,
            &PickerTab::Provider(provider.id.clone()),
            "",
        );
        tallest = tallest.max(units(list.models.len(), list.legacy.len()));
    }
    let favorites = picker_list(&s.model.providers, &PickerTab::Favorites, "");
    tallest = tallest.max(units(favorites.models.len(), favorites.legacy.len()));
    ((tallest + LIST_CHROME_UNITS) * 4.0 + 1.0).min(MAX_HEIGHT)
}

fn content(s: &AppState, thread: &ThreadId, open: &Open, entries: Vec<Row>, p: &Palette) -> El {
    let show_sidebar = !open.is_searching();
    let list_background = super::muted_over(p, 0.40);
    let notice = provider_notice(s, open, p);
    let mut body = row()
        .key("composer/model-picker-content")
        .w_full()
        .h_full()
        .min_h(0.0)
        .clip_rounded(7.0);
    if show_sidebar {
        body = body.child(sidebar::sidebar(s, open));
    }
    let mut list_column = col()
        .key("composer/model-picker-list-column")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .fill(list_background);
    if show_sidebar {
        // `border-l border-border/70`, inside the flex row.
        list_column = list_column
            .border_sides([0.0, 0.0, 0.0, 1.0], over(p.popover, p.border, 0.70))
            .border_layout();
    }
    list_column = list_column.child(search(open, p));
    if let Some(list) = list(
        thread,
        open,
        entries,
        ListStyle {
            p: *p,
            background: list_background,
        },
        notice.is_none(),
    ) {
        list_column = list_column.child(list);
    }
    if let Some(notice) = notice {
        list_column = list_column.child(notice);
    }
    body.child(list_column)
}

/// `ModelPickerProviderNotices`: when the open provider tab cannot be used, its message sits under
/// the list (`border-t border-border/70 p-2`, a `text-xs leading-snug` paragraph clamped to three
/// lines). Upstream pairs it with an "Open provider setup" button; the app has no provider-setup
/// navigation intent yet, so only the message is drawn.
fn provider_notice(s: &AppState, open: &Open, p: &Palette) -> Option<El> {
    if open.is_searching() {
        return None;
    }
    let PickerTab::Provider(id) = &open.tab else {
        return None;
    };
    let provider = s.model.provider(id)?;
    if provider.ready {
        return None;
    }
    let message = provider
        .status_message
        .as_deref()
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| provider.unavailable_reason());
    Some(
        col()
            .key("composer/model-picker-provider-notice")
            .w_full()
            .shrink()
            .padding(8.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], over(p.popover, p.border, 0.70))
            .border_layout()
            .child(
                col()
                    .key("composer/model-picker-provider-notice-body")
                    .px(4.0)
                    .py(6.0)
                    .child(
                        text(message)
                            .font(type_scale::XS.lh(16.5))
                            .color(p.muted_fg)
                            .max_lines(3),
                    ),
            ),
    )
}

struct ListStyle {
    p: Palette,
    background: Color,
}

/// `ComboboxSearchInput`: `px-3 pt-2.5`, a bottom-bordered line with a 16 pt search mark at its
/// left and a 26 pt search field inset 20 pt.
fn search(open: &Open, p: &Palette) -> El {
    let line = row()
        .key("composer/model-picker-search-line")
        .w_full()
        .pb(6.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], over(p.popover, p.border, 0.70))
        .border_layout()
        .child(
            text_input(&open.query, type_scale::SM.lh(SEARCH_HEIGHT))
                .key(sidebar::SEARCH_KEY)
                .label("Search models")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .h(SEARCH_HEIGHT)
                .pl(20.0)
                .color(p.fg)
                .caret_color(p.fg)
                .placeholder("Search models...", p.muted_fg)
                .autofocus()
                .on_edit(|s: &mut AppState| {
                    &mut s
                        .slots
                        .get_mut::<State>()
                        .open_mut()
                        .expect("the search field exists while the picker is open")
                        .query
                })
                .on_input_change(|s: &mut AppState, _tx: &mut Tx| {
                    if let Some(open) = s.slots.get_mut::<State>().open_mut() {
                        open.highlighted = None;
                    }
                })
                .on_input_key(|s: &mut AppState, event: &KeyEvent, tx: &mut Tx| {
                    on_search_key(s, event, tx)
                }),
        )
        .child(
            icon(&SEARCH_ICON, 16.0)
                .key("composer/model-picker-search-icon")
                .absolute(0.0, 6.0)
                .color(p.muted_fg)
                .opacity(0.55)
                .a11y_hidden(),
        );
    row()
        .key("composer/model-picker-search-frame")
        .w_full()
        .shrink()
        .px(12.0)
        .pt(10.0)
        .child(line)
}

/// Keyboard navigation while the search field has focus: Up/Down move the auto-highlight,
/// Return picks it, Escape closes.
fn on_search_key(s: &mut AppState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.mods.cmd || event.mods.ctrl || event.mods.alt {
        return false;
    }
    let Some(thread) = s.selected_thread().cloned() else {
        return false;
    };
    match event.key {
        Key::Escape => {
            s.slots.get_mut::<State>().close();
            true
        }
        Key::Down | Key::Up => {
            let step = if event.key == Key::Down { 1 } else { -1 };
            let moved = {
                let Some(open) = s.slots.get::<State>().and_then(State::open) else {
                    return false;
                };
                let entries = rows::rows(s, &thread, open);
                let current = rows::highlighted(&entries, open.highlighted.as_ref());
                rows::move_highlight(&entries, current.as_ref(), step)
                    .map(|next| (next.clone(), key_for(&entries, Some(&next))))
            };
            match moved {
                Some((selection, key)) => {
                    if let Some(key) = key {
                        tx.scroll_into_view(key);
                    }
                    if let Some(open) = s.slots.get_mut::<State>().open_mut() {
                        open.highlighted = Some(selection);
                    }
                    true
                }
                None => false,
            }
        }
        Key::Enter => {
            let selection = {
                let Some(open) = s.slots.get::<State>().and_then(State::open) else {
                    return false;
                };
                let entries = rows::rows(s, &thread, open);
                rows::highlighted(&entries, open.highlighted.as_ref())
            };
            match selection {
                Some(selection) => {
                    choose(s, &thread, selection);
                    true
                }
                None => false,
            }
        }
        _ => false,
    }
}

fn key_for(entries: &[Row], selection: Option<&ModelSelection>) -> Option<String> {
    let selection = selection?;
    entries.iter().find_map(|row| match row {
        Row::Model(item) if &item.selection == selection => Some(item.key()),
        _ => None,
    })
}

fn choose(s: &mut AppState, thread: &ThreadId, selection: ModelSelection) {
    s.send(Intent::SelectModel {
        thread: Some(thread.clone()),
        selection,
    });
    s.slots.get_mut::<State>().close();
}

/// The `pl-2 pr-px py-1.5` scrolled list, one virtual row per entry; `None` when there is nothing
/// to draw (a provider notice takes the empty state's place).
fn list(
    thread: &ThreadId,
    open: &Open,
    entries: Vec<Row>,
    style: ListStyle,
    show_empty: bool,
) -> Option<El> {
    if entries.is_empty() {
        if !show_empty {
            return None;
        }
        let label = if open.tab == PickerTab::Favorites && !open.is_searching() {
            "No favorites yet"
        } else {
            "No models found"
        };
        return Some(
            col()
                .key("composer/model-picker-empty")
                .w_full()
                .py(8.0)
                .center()
                .child(text(label).font(type_scale::SM).color(style.p.muted_fg)),
        );
    }
    let highlighted = rows::highlighted(&entries, open.highlighted.as_ref());
    let favorites_tab = open.tab == PickerTab::Favorites && !open.is_searching();
    let last = entries.len().saturating_sub(1);
    let data = Rc::new(entries);
    let keys = data.clone();
    let build = data.clone();
    let select_thread = thread.clone();
    let highlight = highlighted.clone();
    let p = style.p;
    let background = style.background;
    Some(
        col()
            .key("composer/model-picker-list")
            .role("listbox")
            .label("Models")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(24.0)
            .child(
                col()
                    .key("composer/model-picker-rows")
                    .w_full()
                    .pl(8.0)
                    .pr(1.0)
                    .py(6.0)
                    .growth(GrowthSpec::default())
                    .virtual_rows(
                        data.len(),
                        ROW_ESTIMATE,
                        move |_: &AppState, index| Cow::Owned(keys[index].key()),
                        move |_s: &AppState, index| {
                            row_view(
                                &p,
                                background,
                                highlight.as_ref(),
                                favorites_tab,
                                &select_thread,
                                &build[index],
                                index == last,
                            )
                        },
                    ),
            ),
    )
}

fn row_view(
    p: &Palette,
    background: Color,
    highlighted: Option<&ModelSelection>,
    favorites_tab: bool,
    thread: &ThreadId,
    row: &Row,
    last: bool,
) -> El {
    let key = match row {
        Row::Model(item) => item.key(),
        Row::LegacyToggle { provider, .. } => {
            format!("composer/model-picker/legacy/{}", provider.0)
        }
    };
    let built = match row {
        Row::Model(item) => model_row(p, background, highlighted, favorites_tab, thread, item),
        Row::LegacyToggle { provider, expanded } => {
            legacy_toggle(p, background, provider, *expanded)
        }
    };
    if last {
        built
    } else {
        col()
            .key(format!("{key}/slot"))
            .w_full()
            .child(built)
            .child(el().w_full().h(SEPARATOR_HEIGHT).a11y_hidden())
    }
}

/// `ModelListRow`: a 16 pt provider mark, the model's display name, a check when selected, the
/// sub-provider, New/Unavailable badges, and the favorite star trailing.
fn model_row(
    p: &Palette,
    background: Color,
    highlighted: Option<&ModelSelection>,
    favorites_tab: bool,
    thread: &ThreadId,
    item: &ModelItem,
) -> El {
    let highlighted_here = highlighted == Some(&item.selection);
    let hover = over(background, p.fg, 0.09);
    let id = thread.clone();
    let selection = item.selection.clone();
    let mut content = row().grow(1.0).min_w(0.0).gap(8.0).center_y().child(
        text(item.name.clone())
            .key("composer/model-picker-row-name")
            .font(ROW_TEXT)
            .color(p.fg)
            .min_w(0.0)
            .truncate(),
    );
    if item.selected {
        content = content.child(icons::check(p, 14.0));
    }
    if let Some(sub_provider) = &item.sub_provider {
        content = content.child(
            text(sub_provider.clone())
                .font(type_scale::XS)
                .color(over(background, p.muted_fg, 0.70))
                .shrink()
                .truncate(),
        );
    }
    if item.is_new {
        content = content.child(new_badge(p, background));
    }
    if item.unavailable {
        // `Badge variant="outline" size="sm"`.
        // TODO(t3-ui): badge `size="sm"` (16 pt tall, 10 pt text).
        content = content.child(badge(p, "Unavailable", BadgeVariant::Outline));
    }
    let star = favorite_button(
        p,
        background,
        item.favorite,
        !(item.favorite && !favorites_tab) && !highlighted_here,
        item.selection.clone(),
    );
    row()
        .key(item.key())
        .role("option")
        .label(format!("{}, {}", item.name, item.provider_name))
        .checked(item.selected)
        .w_full()
        .min_h(ROW_HEIGHT)
        .px(8.0)
        .py(4.0)
        .gap(8.0)
        .radius(4.0)
        .cursor(Cursor::Pointer)
        .fill(if highlighted_here {
            hover
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(hover)
        .hover_group()
        .on_press(move |s: &mut AppState| choose(s, &id, selection.clone()))
        .child(icons::provider_mark(
            &item.driver,
            &item.provider_name,
            16.0,
            item.show_instance_badge,
            p.popover,
            p.fg,
            p,
        ))
        .child(content)
        .child(star)
}

/// The Legacy section toggle (`Show more`/`Show less`), trailing its tab's models.
fn legacy_toggle(
    p: &Palette,
    background: Color,
    provider: &t3_kernel::ProviderInstanceId,
    expanded: bool,
) -> El {
    let label = if expanded { "Show less" } else { "Show more" };
    let id = provider.clone();
    row()
        .key(format!("composer/model-picker/legacy/{}", provider.0))
        .role("button")
        .label(label)
        .w_full()
        .min_h(ROW_HEIGHT)
        .px(8.0)
        .py(4.0)
        .radius(4.0)
        .cursor(Cursor::Pointer)
        .hover_fill(over(background, p.fg, 0.09))
        .hover_group()
        .on_press(move |s: &mut AppState| {
            if let Some(open) = s.slots.get_mut::<State>().open_mut() {
                open.toggle_legacy(&id);
                open.highlighted = None;
            }
        })
        .child(
            text(label)
                .font(ROW_TEXT)
                .color(p.muted_fg)
                .group_color(p.fg),
        )
}

fn new_badge(p: &Palette, background: Color) -> El {
    // `rounded border border-update/35 bg-update/15 px-0.5 py-px text-3xs font-bold uppercase
    // leading-none tracking-wide text-update-foreground`. `--update` is `--primary`.
    // TODO(t3-ui): the `text-3xs` (10 pt) caption size and `--update` tokens.
    el().h(16.0)
        .px(2.0)
        .radius(4.0)
        .center()
        .fill(over(background, p.primary, 0.15))
        .border(1.0, over(background, p.primary, 0.35))
        .border_layout()
        .child(
            text("New")
                .font(type_scale::XS_MEDIUM.tracking(0.4))
                .color(p.primary)
                .text_case(rune::TextCase::Uppercase),
        )
}

/// The star button (`icon-xs`, ghost-muted). Hidden until the row is hovered or highlighted
/// unless the model is a favorite outside Favorites; in Favorites every row is starred, so the
/// star only appears on hover, as upstream's `favoriteStarOnHover`.
fn favorite_button(
    p: &Palette,
    background: Color,
    favorite: bool,
    hidden: bool,
    selection: ModelSelection,
) -> El {
    let label = if favorite {
        "Remove from favorites"
    } else {
        "Add to favorites"
    };
    let button = row()
        .key("composer/model-picker-row-favorite")
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .size(24.0, 24.0)
        .shrink()
        .center()
        .radius(8.0)
        .hover_fill(over(background, p.fg, 0.04))
        .press_on_return()
        .on_press(move |s: &mut AppState| {
            s.send(Intent::ToggleFavoriteModel(selection.clone()));
        })
        .child(icons::star(p, favorite, 12.0));
    if hidden {
        button.group_opacity(0.0, 1.0)
    } else {
        button
    }
}
