//! The diff panel's toolbar: the scope/turn button, the turn's `+N -N`, collapse-all, the
//! stacked/split toggle and word wrap. Upstream: `DiffPanel.tsx`'s `headerRow` and
//! `DiffPanelShell.tsx`'s 40 pt header row.

use rune::{Align, Color, El, Icon, icon, row, text};
use rune_kit::diff::DiffMode;
use t3_kernel::{AppState, Intent, TurnDiff};
use t3_ui::primitives::menu::{Menu, MenuEntry, MenuItem, MenuWidth};
use t3_ui::{Palette, type_scale};

use crate::icons;
use crate::state::{self, DiffPanelState, TurnMenu};

/// The header row and, when the turn menu is open, its popup (attached at the panel root so it
/// draws over the diff).
pub fn view(
    s: &AppState,
    p: &Palette,
    selected: Option<&TurnDiff>,
    latest: Option<&TurnDiff>,
) -> (El, Option<El>) {
    let st = s.slots.get::<DiffPanelState>();
    let scope_label = scope_label(selected, latest);
    let trigger = row()
        .h(24.0)
        .px(8.0)
        .gap(6.0)
        .radius(8.0)
        .fill(p.secondary)
        .hover_fill(p.accent)
        .press_fill(p.accent)
        .role("button")
        .label(format!("Diff scope: {scope_label}"))
        .focusable(true)
        .focus_ring(2.0, -2.0, p.primary)
        .child(
            text(scope_label)
                .font(type_scale::XS_MEDIUM)
                .color(p.secondary_fg)
                .truncate(),
        )
        .child(
            icon(&icons::CHEVRON_DOWN, 14.0)
                .color(p.muted_fg)
                .opacity(0.7),
        )
        .on_press(|s: &mut AppState| {
            s.slots.get_mut::<DiffPanelState>().turn_menu = TurnMenu::Open;
        });

    let menu_phase = st.map_or(TurnMenu::Closed, |st| st.turn_menu);
    let mut menu = Menu::new("diff-panel/scope")
        .trigger(trigger)
        .open(menu_phase != TurnMenu::Closed)
        .align(Align::Start)
        .width(MenuWidth::Content)
        .on_close(|s: &mut AppState| {
            s.slots.get_mut::<DiffPanelState>().turn_menu = TurnMenu::Closed;
        });
    let latest_run = latest.map(|turn| turn.run.clone());
    let latest_checked = latest_run
        .as_ref()
        .is_none_or(|run| selected.is_some_and(|turn| &turn.run == run));
    menu = menu.item(
        MenuItem::new("Latest turn")
            .key("diff-panel/scope-latest")
            .radio(latest_checked)
            .close_on_select(true)
            .on_select(move |s: &mut AppState| {
                s.send(Intent::SelectDiffTurn(latest_run.clone()));
            }),
    );
    if latest.is_some() {
        let mut turns: Vec<MenuEntry<AppState>> = Vec::new();
        for turn in &s.model.turn_diffs {
            let run = turn.run.clone();
            turns.push(MenuEntry::Item(
                MenuItem::new(format!("Turn {}", turn.turn_count))
                    .radio(selected.is_some_and(|t| t.run == turn.run))
                    .detail(short_time(turn.completed_at_ms))
                    .close_on_select(true)
                    .on_select(move |s: &mut AppState| {
                        s.send(Intent::SelectDiffTurn(Some(run.clone())));
                    }),
            ));
        }
        menu = menu.item(
            MenuItem::new("Turn")
                .submenu(turns, menu_phase == TurnMenu::Turns)
                .on_submenu(|s: &mut AppState, open| {
                    s.slots.get_mut::<DiffPanelState>().turn_menu = if open {
                        TurnMenu::Turns
                    } else {
                        TurnMenu::Open
                    };
                }),
        );
    }
    let trigger_el = menu.trigger_el();
    let popup = menu.popup(p);

    let (additions, deletions) = selected.map(TurnDiff::totals).unwrap_or((0, 0));
    let has_files = selected.is_some_and(|t| !t.patch.files().is_empty());
    let all_collapsed = st.is_some_and(DiffPanelState::all_collapsed);
    let mode = st.map_or(DiffMode::Unified, |st| st.mode);
    let wrap = st.is_none_or(|st| st.wrap);

    let mut right = row()
        .key("diff-panel/header-actions")
        .shrink()
        .items_center()
        .gap(4.0);
    if has_files {
        right = right.child(
            row()
                .key("diff-panel/stats")
                .role("group")
                .label(format!("{additions} additions, {deletions} deletions"))
                .items_center()
                .gap(4.0)
                .mr(4.0)
                .child(
                    text(format!("+{}", compact(additions)))
                        .key("diff-panel/additions")
                        .font(type_scale::XS.mono())
                        // --diff-addition-foreground is emerald-400/700, the palette's success_fg.
                        .color(p.success_fg),
                )
                .child(
                    text(format!("-{}", compact(deletions)))
                        .key("diff-panel/deletions")
                        .font(type_scale::XS.mono())
                        .color(p.destructive),
                ),
        );
        right = right.child(icon_button(
            p,
            "diff-panel/collapse-all",
            if all_collapsed {
                "Expand all files"
            } else {
                "Collapse all files"
            },
            if all_collapsed {
                &icons::CHEVRONS_UP_DOWN
            } else {
                &icons::CHEVRONS_DOWN_UP
            },
            state::toggle_all_files,
        ));
    }
    right = right
        .child(mode_toggle(p, mode))
        .child(wrap_toggle(p, wrap));

    let header = row()
        .key("diff-panel/header")
        .w_full()
        .h(40.0)
        .px(16.0)
        .gap(8.0)
        .center_y()
        .fill(p.bg)
        // TODO(t3-ui): --border at 60% (`border-border/60`); `Palette` has the opaque border.
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .border_layout()
        .child(trigger_el)
        .child(row().key("diff-panel/header-space").grow(1.0).a11y_hidden())
        .child(right);
    (header, popup)
}

/// Upstream's scope label: "Latest turn" for the newest (and for no selection), else "Turn N".
fn scope_label(selected: Option<&TurnDiff>, latest: Option<&TurnDiff>) -> String {
    match selected {
        Some(turn) if latest.is_none_or(|latest| latest.run != turn.run) => {
            format!("Turn {}", turn.turn_count)
        }
        _ => "Latest turn".to_string(),
    }
}

fn icon_button(
    p: &Palette,
    key: &str,
    label: &str,
    mark: &'static Icon,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    el_button(p, key, label, mark, false, on_press)
}

fn el_button(
    p: &Palette,
    key: &str,
    label: &str,
    mark: &'static Icon,
    pressed: bool,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .size(28.0, 28.0)
        .center()
        .radius(8.0)
        .fill(if pressed {
            p.secondary
        } else {
            Color::TRANSPARENT
        })
        .border(1.0, if pressed { p.input } else { Color::TRANSPARENT })
        .hover_group()
        .hover_fill(p.accent)
        .press_fill(p.accent)
        .focus_ring(2.0, -2.0, p.primary)
        .child(
            icon(mark, 14.0)
                .color(if pressed { p.fg } else { p.muted_fg })
                .group_color(p.fg),
        )
        .on_press(on_press)
}

/// `ToggleGroup variant="segmented"` with the stacked and split choices.
fn mode_toggle(p: &Palette, mode: DiffMode) -> El {
    let segment = |key: &'static str,
                   label: &'static str,
                   mark: &'static Icon,
                   active: bool,
                   target: DiffMode| {
        row()
            .key(key)
            .role("button")
            .label(label)
            .help(label)
            .focusable(true)
            .size(30.0, 24.0)
            .center()
            .radius(6.0)
            .fill(if active {
                p.secondary
            } else {
                Color::TRANSPARENT
            })
            .border(1.0, if active { p.input } else { Color::TRANSPARENT })
            .hover_group()
            .hover_fill(p.accent)
            .focus_ring(2.0, -2.0, p.primary)
            .child(
                icon(mark, 14.0)
                    .color(if active { p.fg } else { p.muted_fg })
                    .group_color(p.fg),
            )
            .on_press(move |s: &mut AppState| state::set_mode(s, target))
    };
    row()
        .key("diff-panel/layout")
        .role("group")
        .label("Diff layout")
        .h(28.0)
        .padding(2.0)
        .radius(8.0)
        .fill(p.muted)
        .border(1.0, p.border)
        .border_layout()
        .child(segment(
            "diff-panel/layout-stacked",
            "Stacked diff view",
            &icons::ROWS_3,
            mode == DiffMode::Unified,
            DiffMode::Unified,
        ))
        .child(segment(
            "diff-panel/layout-split",
            "Split diff view",
            &icons::COLUMNS_2,
            mode == DiffMode::Split,
            DiffMode::Split,
        ))
}

fn wrap_toggle(p: &Palette, wrap: bool) -> El {
    el_button(
        p,
        "diff-panel/wrap",
        if wrap {
            "Disable diff line wrapping"
        } else {
            "Enable diff line wrapping"
        },
        &icons::TEXT_WRAP,
        wrap,
        state::toggle_wrap,
    )
}

/// `formatCompactDiffCount` (`DiffStatLabel.tsx`): `999`, `1.2k`, `12k`, `1.3m`, `2b`.
fn compact(value: u32) -> String {
    let value = value as f64;
    if value < 1000.0 {
        return format!("{}", value as u32);
    }
    let scaled = |unit: f64, suffix: &str| {
        let n = value / unit;
        // JavaScript's `toFixed(1)` for a count under ten, `Math.round` for the rest.
        let n = if n < 10.0 {
            (n * 10.0).round() / 10.0
        } else {
            n.round()
        };
        if n.fract() == 0.0 {
            format!("{n:.0}{suffix}")
        } else {
            format!("{n:.1}{suffix}")
        }
    };
    if value < 999_500.0 {
        scaled(1_000.0, "k")
    } else if value < 999_500_000.0 {
        scaled(1_000_000.0, "m")
    } else {
        scaled(1_000_000_000.0, "b")
    }
}

/// `formatShortTimestamp` at the default locale and UTC (fixtures fix the clock): `4:06 AM`.
fn short_time(ms: i64) -> String {
    let minutes = ms.div_euclid(60_000).rem_euclid(24 * 60);
    let (hour, minute) = (minutes / 60, minutes % 60);
    let hour = (hour + 11) % 12 + 1;
    let suffix = if minutes < 12 * 60 { "AM" } else { "PM" };
    format!("{hour}:{minute:02} {suffix}")
}

#[cfg(test)]
mod tests {
    use super::{compact, short_time};

    #[test]
    fn short_timestamps_are_twelve_hour() {
        assert_eq!(short_time(0), "12:00 AM");
        assert_eq!(short_time(9 * 3_600_000 + 41 * 60_000), "9:41 AM");
        assert_eq!(short_time(13 * 3_600_000 + 5 * 60_000), "1:05 PM");
        assert_eq!(short_time(23 * 3_600_000 + 59 * 60_000), "11:59 PM");
    }

    /// `formatCompactDiffCount`'s cases (`DiffStatLabel.tsx`).
    #[test]
    fn diff_counts_are_compact() {
        assert_eq!(compact(0), "0");
        assert_eq!(compact(999), "999");
        assert_eq!(compact(1_000), "1k");
        assert_eq!(compact(1_250), "1.3k");
        assert_eq!(compact(12_400), "12k");
        assert_eq!(compact(999_499), "999k");
        assert_eq!(compact(1_250_000), "1.3m");
        assert_eq!(compact(2_000_000_000), "2b");
    }
}
