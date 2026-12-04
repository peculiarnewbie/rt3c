//! The palette checked against Chromium's own pixels.

use super::*;

fn hex(c: Color) -> String {
    c.hex()[..7].to_owned()
}

/// A translucent CSS colour's composite can land a channel one step either side of [`over`]:
/// Chromium mixes colour-mix channels in floats before quantising. The pixel is still the one
/// Chromium painted.
fn near(got: &str, want: &str) -> bool {
    (1..7).step_by(2).all(|i| {
        let a = u8::from_str_radix(&got[i..i + 2], 16).unwrap();
        let b = u8::from_str_radix(&want[i..i + 2], 16).unwrap();
        a.abs_diff(b) <= 1
    })
}

/// Chromium's own pixels for the CSS behind each colour (each expression drawn as a swatch in
/// Playwright's headless Chromium and read back; `parity/README.md`, "Checking a colour").
#[test]
fn matches_chromium() {
    let d = palette(true);
    let cases = [
        (d.card, "#111111"),
        (d.muted, "#080808"),
        (d.accent, "#0a0a0a"),
        (d.border, "#141414"),
        (d.input, "#1c1c1c"),
        (d.muted_fg, "#a1a1a1"),
        (d.fg, "#f5f5f5"),
        (d.primary, "#346bf1"),
        (d.destructive, "#fb414a"),
        (d.destructive_fg, "#ff6467"),
        (d.info, "#2b7fff"),
        (d.info_fg, "#50a2ff"),
        (d.success, "#00bc7d"),
        (d.success_fg, "#00d492"),
        (d.warning, "#fe9a00"),
        (d.warning_fg, "#ffb900"),
        (d.error, "#fb414a"),
        (d.error_fg, "#ff6467"),
        (d.guest, "#e12afb"),
        (d.guest_fg, "#f4a8ff"),
        (d.indigo, "#a3b3ff"),
        (d.provider_claude, "#d97757"),
        (d.secondary_label, "#a1a1a1"),
        (d.sidebar_secondary_label, "#8f8f8f"),
        (d.sidebar_icon, "#8b8b8b"),
        (d.ring, "#346bf1"),
        (d.sidebar_ring, "#244ba9"),
        (d.sidebar, "#040404"),
        (d.sidebar_row_hover, "#131313"),
        (d.sidebar_row_active, "#1a1b1b"),
        (d.sidebar_row_selected, "#111111"),
        (d.input_32, "#090909"),
        (d.input_48, "#0d0d0d"),
        (d.input_64, "#121212"),
        (d.card_border, "#232323"),
        (d.card_edge, "#1f1f1f"),
        (d.control_edge, "#171717"),
        (d.card_40, "#070707"),
        (d.card_60, "#0a0a0a"),
        (d.card_40_divider, "#111111"),
        (d.accent_10, "#010101"),
        (d.accent_30, "#030303"),
        (d.border_60, "#0c0c0c"),
        (d.border_70, "#0e0e0e"),
        (d.native_checkbox, "#0075ff"),
        (d.dropdown_glass, "#0e0e0e"),
        (d.dialog_inset, "#1a1a1a"),
        (d.root_sidebar.bg, "#111111"),
        (d.root_sidebar.row_hover, "#1a1a1a"),
        (d.root_sidebar.row_active, "#1a1a1a"),
        (d.root_sidebar.row_selected, "#181818"),
        (d.root_sidebar.muted_fg, "#a1a1a1"),
        (d.root_sidebar.icon, "#8b8b8b"),
        (d.root_sidebar.secondary_label, "#a1a1a1"),
    ];
    let l = palette(false);
    let light = [
        (l.bg, "#fcfcfc"),
        (l.fg, "#18181b"),
        (l.muted_fg, "#71717b"),
        (l.accent, "#f4f4f5"),
        (l.border, "#e4e4e7"),
        (l.input, "#d4d4d8"),
        (l.primary, "#1b4ed8"),
        (l.destructive, "#fb2c36"),
        (l.destructive_fg, "#c10007"),
        (l.info, "#2b7fff"),
        (l.info_fg, "#1447e6"),
        (l.success, "#00bc7d"),
        (l.success_fg, "#007a55"),
        (l.warning, "#fe9a00"),
        (l.warning_fg, "#bb4d00"),
        (l.error, "#fb2c36"),
        (l.error_fg, "#c10007"),
        (l.guest, "#e12afb"),
        (l.guest_fg, "#c800de"),
        (l.indigo, "#4f39f6"),
        (l.provider_claude, "#d97757"),
        (l.secondary_label, "#71717b"),
        (l.sidebar_secondary_label, "#71717b"),
        (l.sidebar_icon, "#85868e"),
        (l.ring, "#1b4ed8"),
        (l.sidebar_ring, "#5e82e2"),
        (l.sidebar, "#f9f9f9"),
        (l.sidebar_row_ring, "#ececee"),
        (l.input_32, "#fcfcfc"),
        (l.input_48, "#fcfcfc"),
        (l.input_64, "#fcfcfc"),
        (l.card_border, "#e4e4e7"),
        (l.card_edge, "#f5f5f5"),
        (l.control_edge, "#f2f2f2"),
        (l.card_40, "#fdfdfd"),
        (l.card_60, "#fefefe"),
        (l.card_40_divider, "#f0f0f2"),
        (l.accent_10, "#fbfbfb"),
        (l.accent_30, "#fafafa"),
        (l.border_60, "#eeeef0"),
        (l.border_70, "#ebebed"),
        (l.native_checkbox, "#0075ff"),
        (l.dropdown_glass, "#ffffff"),
        (l.dialog_inset, "#ffffff"),
        (l.root_sidebar.bg, "#fafafa"),
        (l.root_sidebar.row_hover, "#fcfcfc"),
        (l.root_sidebar.row_active, "#ffffff"),
        (l.root_sidebar.row_selected, "#ffffff"),
        (l.root_sidebar.muted_fg, "#71717b"),
        (l.root_sidebar.icon, "#85868e"),
        (l.root_sidebar.secondary_label, "#71717b"),
    ];
    for (got, want) in cases.into_iter().chain(light) {
        assert_eq!(hex(got), want);
    }
    // Translucent tokens: the pixel Chromium paints for the CSS colour over #777777 (the
    // backdrops) or over the page (shadows), computed the way the renderer composites it.
    let gray = c("#777777");
    let translucent = [
        (d.dialog_backdrop, gray, "#2b2b2b"),
        (d.media_backdrop, gray, "#1e1e1e"),
        (d.shadow_xs, d.bg, "#000000"),
        (d.shadow_sm, d.bg, "#000000"),
        (d.shadow_xl, d.bg, "#000000"),
        (d.shadow_modal, d.bg, "#000000"),
        (d.shadow_dialog, d.bg, "#000000"),
        (d.shadow_menu, d.bg, "#000000"),
        (l.dialog_backdrop, gray, "#c6c6c6"),
        (l.media_backdrop, gray, "#1e1e1e"),
        (l.shadow_xs, l.bg, "#efefef"),
        (l.shadow_sm, l.bg, "#efefef"),
        (l.shadow_xl, l.bg, "#bdbdbd"),
        (l.shadow_modal, l.bg, "#979797"),
        (l.shadow_dialog, l.bg, "#585858"),
        (l.shadow_menu, l.bg, "#727272"),
    ];
    for (got, under, want) in translucent {
        let painted = hex(over(under, got, got.a));
        assert!(near(&painted, want), "{painted} vs {want}");
    }
    // An inset highlight is a shadow, not a fill: it keeps its alpha.
    assert_eq!(d.control_highlight.a, 0.16);
    assert_eq!(l.control_highlight.a, 0.16);
}

/// `ProjectMonogram`'s text and tile in every project colour, in upstream's order.
#[test]
fn project_colors_match_chromium() {
    let d = palette(true);
    let dark = [
        "#99a1af", "#ff6467", "#ff8904", "#ffb900", "#fdc700", "#9ae600", "#05df72",
        "#00d492", "#00d5be", "#00d3f3", "#00bcff", "#50a2ff", "#7c86ff", "#a684ff",
        "#c27aff", "#ed6aff", "#fb64b6", "#ff637e",
    ];
    let dark_tiles = [
        "#151718", "#240e0e", "#241301", "#241a00", "#231c00", "#162000", "#011f10",
        "#001e14", "#001e1b", "#001e22", "#001a24", "#0b1724", "#111324", "#171224",
        "#1b1125", "#210f24", "#230e19", "#240e12",
    ];
    let l = palette(false);
    let light = [
        "#4a5565", "#e7000b", "#f54a00", "#e17100", "#d08700", "#5ea500", "#00a63e",
        "#009966", "#009689", "#0092b8", "#0084d1", "#155dfc", "#4f39f6", "#7f22fe",
        "#9810fa", "#c800de", "#e60076", "#ec003f",
    ];
    let light_tiles = [
        "#e1e3e5", "#f7d4d9", "#f9e1d1", "#f7e7d1", "#f4ead1", "#e4eed1", "#d1eee0",
        "#d1ece5", "#d1ecea", "#d1ebf1", "#d1e9f4", "#dae4fa", "#e2dff9", "#e9dcfb",
        "#ecd9fa", "#f3d3f6", "#f7d4e8", "#f8d2e0",
    ];
    for i in 0..PROJECT_COLOR_COUNT {
        assert_eq!(hex(d.project_colors[i].fg), dark[i], "{}", PROJECT_FG[i].0);
        assert_eq!(hex(d.project_colors[i].tile), dark_tiles[i], "{}", PROJECT_TILE[i].0);
        assert_eq!(hex(l.project_colors[i].fg), light[i], "{}", PROJECT_FG[i].0);
        assert_eq!(hex(l.project_colors[i].tile), light_tiles[i], "{}", PROJECT_TILE[i].0);
    }
}
