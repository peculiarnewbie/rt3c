//! `ThemeLibrary` at its default: the `Color scheme` tiles and the built-in theme cards.
//! Upstream: `apps/web/src/components/settings/ThemeSettings.tsx` and
//! `ThemePreviewCircles.tsx` at `UPSTREAM`.
//!
//! The mode tiles are the only live control: upstream's `setAppearanceMode` saves the mode,
//! here `Intent::SetTheme` is the kernel's equivalent and the app shell flips `s.dark`.
//! Theme cards are read-only for now: choosing one needs a theme preference in `t3-kernel`
//! (`Intent::SetTheme` only carries [`t3_kernel::ThemeMode`]), so the cards show the default
//! standard theme as active and list the rest without a click action.

use rune::{El, TextStyle, col, el, row, text};
use t3_kernel::{AppState, Intent, ThemeMode};
use t3_ui::primitives::settings::{self, Appearance, ThemeSwatch, WireframePanes};
use t3_ui::{Palette, palette, type_scale};

/// `h3` in the library: `text-base font-semibold text-foreground`.
fn heading_font() -> TextStyle {
    // TODO(t3-ui): `text-base font-semibold` (16 pt/600 and a 24 pt line height); type_scale
    // has 16 pt/400 (`BASE`) and 14 pt/600 (`TITLE`), so weight and line height are set here.
    TextStyle {
        weight: 600.0,
        line_height: 24.0,
        ..type_scale::BASE
    }
}

pub fn view(s: &AppState) -> El {
    let p = palette(s.dark);
    let mut library = col()
        .key("settings-appearance/theme-library")
        .w_full()
        .gap(12.0)
        .child(heading(
            &p,
            "settings-appearance/color-scheme",
            "Color scheme",
        ))
        .child(mode_tiles(s, &p))
        .child(themes_header(&p));

    let mut grid = el()
        .key("settings-appearance/themes")
        .w_full()
        .auto_fit_columns(256.0)
        .gap(8.0)
        .items_stretch();
    for theme in settings::built_in_themes() {
        grid = grid.child(theme_card(&p, theme));
    }
    library = library.child(grid);
    library
}

/// `renderModeTiles`: `System`, `Light`, `Dark` in a 3-column grid, each a 140 pt wireframe
/// over its label. The picked tile is `bg-accent/30` inside a 2 pt `--ring` border.
fn mode_tiles(s: &AppState, p: &Palette) -> El {
    el()
        .key("settings-appearance/appearance-mode")
        .w_full()
        .equal_columns(3)
        .gap(12.0)
        .role("group")
        .label("Appearance mode")
        .child(mode_tile(s, p, ThemeMode::System, "system", "System"))
        .child(mode_tile(s, p, ThemeMode::Light, "light", "Light"))
        .child(mode_tile(s, p, ThemeMode::Dark, "dark", "Dark"))
}

fn mode_tile(s: &AppState, p: &Palette, mode: ThemeMode, id: &str, label: &str) -> El {
    let active = s.theme == mode;
    let standard = &settings::built_in_themes()[0];
    let panes = match mode {
        ThemeMode::System => WireframePanes::Split(&standard.light, &standard.dark),
        ThemeMode::Light => WireframePanes::Single(&standard.light),
        ThemeMode::Dark => WireframePanes::Single(&standard.dark),
    };
    // Inactive: `border-border/70 bg-card/60`; active: no border plus `bg-accent/30` and the
    // inset `ring-2 ring-ring`. The 2 pt border stands in for the ring.
    // TODO(t3-ui): a `--ring` palette token; `primary` is the closest.
    let border = if active {
        2.0
    } else {
        1.0
    };
    let border_color = if active {
        p.primary
    } else {
        t3_ui::palette::over(p.bg, p.border, 0.7)
    };
    let fill = if active {
        t3_ui::palette::over(p.bg, p.accent, 0.3)
    } else {
        t3_ui::palette::over(p.bg, p.card, 0.6)
    };
    let accessible = match mode {
        ThemeMode::System => "Follow the system appearance",
        ThemeMode::Light => "Use light mode",
        ThemeMode::Dark => "Use dark mode",
    };

    let mut tile = col()
        .key(format!("settings-appearance/mode/{id}"))
        .role("button")
        .label(accessible)
        .focusable(true)
        .w_full()
        .padding(8.0)
        .gap(6.0)
        .radius(12.0)
        .fill(fill)
        .border(border, border_color)
        .border_layout()
        .focus_ring(2.0, -2.0, p.primary)
        .child(settings::wireframe(
            p,
            &format!("settings-appearance/mode/{id}/wireframe"),
            panes,
        ))
        .child(
            row()
                .key(format!("settings-appearance/mode/{id}/label"))
                .w_full()
                .h(16.0)
                .center()
                .child(
                    text(label)
                        .font(type_scale::XS_MEDIUM)
                        .color(if active { p.fg } else { p.muted_fg }),
                ),
        );
    if !active {
        // `hover:bg-accent/10`; the picked tile keeps its accent fill.
        tile = tile
            .hover_group()
            .hover_fill(t3_ui::palette::over(p.bg, p.accent, 0.1));
    }
    tile.on_press(move |s: &mut AppState| s.send(Intent::SetTheme(mode)))
}

/// The `Themes` heading row. Upstream also has "Create theme" and "Add theme" buttons here;
/// both open editors this build has no store for.
fn themes_header(p: &Palette) -> El {
    row()
        .key("settings-appearance/themes-header")
        .w_full()
        .min_h(32.0)
        .px(16.0)
        // `pt-5`: 20 pt above the heading, after the library's `space-y-3`.
        .pt(20.0)
        .center_y()
        .child(
            text("Themes")
                .key("settings-appearance/themes-title")
                .role("heading")
                .font(heading_font())
                .color(p.fg),
        )
}

fn heading(p: &Palette, key: &str, label: &str) -> El {
    row()
        .key(key)
        .w_full()
        .min_h(28.0)
        .px(16.0)
        .center_y()
        .child(
            text(label)
                .role("heading")
                .font(heading_font())
                .color(p.fg),
        )
}

/// `ThemeLibraryCard` at rest: the light and dark preview circles over the theme's name, on
/// `rounded-xl border border-border/70 bg-card/60`.
fn theme_card(p: &Palette, theme: &ThemeSwatch) -> El {
    // The default theme preference is the standard card, whose two halves are both picked.
    let picked = theme.id == "default";
    let circles = row()
        .key(format!("settings-appearance/theme/{}/previews", theme.id))
        .w_full()
        .min_h(64.0)
        .px(12.0)
        .pt(12.0)
        .gap(10.0)
        .justify_center()
        .center_y()
        .child(settings::theme_preview_button(
            p,
            theme,
            Appearance::Light,
            picked,
        ))
        .child(settings::theme_preview_button(
            p,
            theme,
            Appearance::Dark,
            picked,
        ));

    col()
        .key(format!("settings-appearance/theme/{}", theme.id))
        .w_full()
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(t3_ui::palette::over(p.bg, p.card, 0.6))
        .border(1.0, t3_ui::palette::over(p.bg, p.border, 0.7))
        .border_layout()
        .child(circles)
        .child(
            row()
                .key(format!("settings-appearance/theme/{}/footer", theme.id))
                .w_full()
                .px(12.0)
                .pt(8.0)
                .pb(12.0)
                .center_y()
                .child(
                    text(theme.label)
                        .key(format!("settings-appearance/theme/{}/label", theme.id))
                        .font(type_scale::SM_MEDIUM)
                        .color(p.fg)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                ),
        )
}
