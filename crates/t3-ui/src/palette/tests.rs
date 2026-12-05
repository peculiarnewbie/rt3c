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
        (d.diff_addition_fg, "#00d492"),
        (d.diff_deletion_fg, "#ff6467"),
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
        (l.diff_addition_fg, "#007a55"),
        (l.diff_deletion_fg, "#c10007"),
    ];
    for (got, want) in cases.into_iter().chain(light) {
        assert_eq!(hex(got), want);
    }
    // `Palette::field`, `glass`, `composer`, `model_picker` and the Markdown tints: each
    // upstream expression drawn over the surface its doc comment names.
    let tints = |p: &Palette| {
        let (f, g, k, m) = (p.field, p.glass, p.composer, p.model_picker);
        let mut v: Vec<(String, Color)> = [
            ("dialog_footer", p.dialog_footer),
            ("warning_surface", p.warning_surface),
            ("field.on_fill.focus_ring", f.on_fill.focus_ring),
            ("field.on_fill.invalid_border", f.on_fill.invalid_border),
            (
                "field.on_fill.invalid_focus_border",
                f.on_fill.invalid_focus_border,
            ),
            (
                "field.on_fill.invalid_focus_ring",
                f.on_fill.invalid_focus_ring,
            ),
            ("field.on_bg.focus_ring", f.on_bg.focus_ring),
            ("field.on_bg.invalid_border", f.on_bg.invalid_border),
            (
                "field.on_bg.invalid_focus_border",
                f.on_bg.invalid_focus_border,
            ),
            ("field.on_bg.invalid_focus_ring", f.on_bg.invalid_focus_ring),
            ("field.border", f.border),
            ("field.placeholder", f.placeholder),
            ("field.ghost_hover", f.ghost_hover),
            ("glass.border", g.border),
            ("glass.highlight", g.highlight),
            ("glass.checked", g.checked),
            ("glass.focus_border", g.focus_border),
            ("glass.toast_close", g.toast_close),
            ("glass.toast_close_border", g.toast_close_border),
            ("details.row_ink", p.details.row_ink),
            ("details.row_hover", p.details.row_hover),
            ("details.divider", p.details.divider),
            ("composer.surface", k.surface),
            ("composer.outline", k.outline),
            ("composer.hover", k.hover),
            ("composer.trigger_ink", k.trigger_ink),
            ("composer.send_disabled", k.send_disabled),
            ("composer.send_hover", k.send_hover),
            ("composer.send_highlight", k.send_highlight),
            ("composer.stop", k.stop),
            ("composer.stop_highlight", k.stop_highlight),
            ("model_picker.rail", m.rail),
            ("model_picker.rail_hover", m.rail_hover),
            ("model_picker.rail_divider", m.rail_divider),
            ("model_picker.list", m.list),
            ("model_picker.list_border", m.list_border),
            ("model_picker.row_hover", m.row_hover),
            ("model_picker.star_hover", m.star_hover),
            ("model_picker.sub_provider", m.sub_provider),
            ("model_picker.new_fill", m.new_fill),
            ("model_picker.new_border", m.new_border),
        ]
        .into_iter()
        .map(|(name, color)| (name.to_owned(), color))
        .collect();
        if p.dark {
            v.push(("composer.highlight".to_owned(), k.highlight));
        }
        for (name, md) in [
            ("markdown", p.markdown),
            ("message_markdown", p.message_markdown),
        ] {
            let mut fields = vec![
                ("code_fill", md.code_fill),
                ("code_header", md.code_header),
                ("code_button_active", md.code_button_active),
                ("code_button_hover", md.code_button_hover),
                ("table_rule", md.table_rule),
                ("quote_rule", md.quote_rule),
                ("inline_code", md.inline_code),
                ("scroll_thumb", md.scroll_thumb),
                ("scroll_thumb_hover", md.scroll_thumb_hover),
            ];
            if !p.dark {
                fields.push(("code_border", md.code_border));
            }
            v.extend(
                fields
                    .into_iter()
                    .map(|(field, color)| (format!("{name}.{field}"), color)),
            );
        }
        v
    };
    let dark_tints = [
        ("dialog_footer", "#060606"),
        ("warning_surface", "#291900"),
        ("field.on_fill.focus_ring", "#122040"),
        ("field.on_fill.invalid_border", "#601c20"),
        ("field.on_fill.invalid_focus_border", "#a32d32"),
        ("field.on_fill.invalid_focus_ring", "#421618"),
        ("field.on_bg.focus_ring", "#0c1a3a"),
        ("field.on_bg.invalid_border", "#5b171b"),
        ("field.on_bg.invalid_focus_border", "#a02a2f"),
        ("field.on_bg.invalid_focus_ring", "#3c1012"),
        ("field.border", "#242424"),
        ("field.placeholder", "#7f7f7f"),
        ("field.ghost_hover", "#030303"),
        ("glass.border", "#252525"),
        ("glass.highlight", "#171717"),
        ("glass.checked", "#1f1f1f"),
        ("glass.focus_border", "#373737"),
        ("glass.toast_close", "#111111"),
        ("glass.toast_close_border", "#1c1c1c"),
        ("details.row_ink", "#c6c6c6"),
        ("details.row_hover", "#212121"),
        ("details.divider", "#1b1b1b"),
        ("composer.surface", "#0e0e0e"),
        ("composer.outline", "#1a1a1a"),
        ("composer.hover", "#171717"),
        ("composer.trigger_ink", "#c6c6c6"),
        ("composer.send_disabled", "#2a2a2a"),
        ("composer.send_hover", "#2f60d9"),
        ("composer.send_highlight", "#5482f3"),
        ("composer.stop", "#e33c44"),
        ("composer.stop_highlight", "#e75b62"),
        ("model_picker.rail", "#101010"),
        ("model_picker.rail_hover", "#272727"),
        ("model_picker.rail_divider", "#1d1d1d"),
        ("model_picker.list", "#111111"),
        ("model_picker.list_border", "#1e1e1e"),
        ("model_picker.row_hover", "#252525"),
        ("model_picker.star_hover", "#1a1a1a"),
        ("model_picker.sub_provider", "#767676"),
        ("model_picker.new_fill", "#161e32"),
        ("model_picker.new_border", "#203874"),
        ("composer.highlight", "#151515"),
        ("markdown.code_fill", "#090909"),
        ("markdown.code_header", "#b3b3b3"),
        ("markdown.code_button_active", "#101010"),
        ("markdown.code_button_hover", "#121212"),
        ("markdown.table_rule", "#0c0c0c"),
        ("markdown.quote_rule", "#4d4d4d"),
        ("markdown.inline_code", "#191919"),
        ("markdown.scroll_thumb", "#616161"),
        ("markdown.scroll_thumb_hover", "#818181"),
        ("message_markdown.code_fill", "#262626"),
        ("message_markdown.code_header", "#bbbbbb"),
        ("message_markdown.code_button_active", "#2c2c2c"),
        ("message_markdown.code_button_hover", "#2e2e2e"),
        ("message_markdown.table_rule", "#282828"),
        ("message_markdown.quote_rule", "#696969"),
        ("message_markdown.inline_code", "#333333"),
        ("message_markdown.scroll_thumb", "#6d6d6d"),
        ("message_markdown.scroll_thumb_hover", "#878787"),
    ];
    let light_tints = [
        ("dialog_footer", "#fafafa"),
        ("warning_surface", "#fcf4e8"),
        ("field.on_fill.focus_ring", "#c5d2f3"),
        ("field.on_fill.invalid_border", "#fcb1b4"),
        ("field.on_fill.invalid_focus_border", "#fb777e"),
        ("field.on_fill.invalid_focus_ring", "#fbdadc"),
        ("field.on_bg.focus_ring", "#c5d2f3"),
        ("field.on_bg.invalid_border", "#fcb1b4"),
        ("field.on_bg.invalid_focus_border", "#fb777e"),
        ("field.on_bg.invalid_focus_ring", "#fbdadc"),
        ("field.border", "#d4d4d8"),
        ("field.placeholder", "#8a8a8c"),
        ("field.ghost_hover", "#fbfbfb"),
        ("glass.border", "#e7e7e8"),
        ("glass.highlight", "#f4f4f5"),
        ("glass.checked", "#ededed"),
        ("glass.focus_border", "#d5d5d6"),
        ("glass.toast_close", "#ffffff"),
        ("glass.toast_close_border", "#efeff1"),
        ("details.row_ink", "#464649"),
        ("details.row_hover", "#f6f6f6"),
        ("details.divider", "#ededef"),
        ("composer.surface", "#fefefe"),
        ("composer.outline", "#eaeaea"),
        ("composer.hover", "#f4f4f5"),
        ("composer.trigger_ink", "#464649"),
        ("composer.send_disabled", "#e2e2e2"),
        ("composer.send_hover", "#3160db"),
        ("composer.send_highlight", "#3f6ade"),
        ("composer.stop", "#fb414a"),
        ("composer.stop_highlight", "#fb5f67"),
        ("model_picker.rail", "#fdfdfd"),
        ("model_picker.rail_hover", "#e5e5e6"),
        ("model_picker.rail_divider", "#ececee"),
        ("model_picker.list", "#fdfdfd"),
        ("model_picker.list_border", "#ececee"),
        ("model_picker.row_hover", "#e8e8e8"),
        ("model_picker.star_hover", "#f4f4f5"),
        ("model_picker.sub_provider", "#9b9ba2"),
        ("model_picker.new_fill", "#dbe3f7"),
        ("model_picker.new_border", "#97afec"),
        ("markdown.code_fill", "#fafafa"),
        ("markdown.code_header", "#575759"),
        ("markdown.code_button_active", "#fafafa"),
        ("markdown.code_button_hover", "#f4f4f5"),
        ("markdown.table_rule", "#eeeef0"),
        ("markdown.quote_rule", "#b5b5b5"),
        ("markdown.inline_code", "#e4e4e5"),
        ("markdown.scroll_thumb", "#a9a9af"),
        ("markdown.scroll_thumb_hover", "#8d8d95"),
        ("markdown.code_border", "#ebebed"),
        ("message_markdown.code_fill", "#fafafa"),
        ("message_markdown.code_header", "#575759"),
        ("message_markdown.code_button_active", "#fafafa"),
        ("message_markdown.code_button_hover", "#f4f4f5"),
        ("message_markdown.table_rule", "#e7e7ea"),
        ("message_markdown.quote_rule", "#a1a1a3"),
        ("message_markdown.inline_code", "#d5d5d7"),
        ("message_markdown.scroll_thumb", "#a2a2a9"),
        ("message_markdown.scroll_thumb_hover", "#898992"),
        ("message_markdown.code_border", "#ebebed"),
    ];
    for (p, want) in [(&d, &dark_tints[..]), (&l, &light_tints[..])] {
        let got = tints(p);
        assert_eq!(got.len(), want.len(), "every tint has a Chromium pixel");
        for (name, color) in got {
            let (_, hex_want) = want.iter().find(|(n, _)| *n == name).expect(&name);
            assert_eq!(hex(color), *hex_want, "{name} (dark: {})", p.dark);
        }
    }
    assert_eq!(l.composer.highlight, Color::TRANSPARENT);
    assert_eq!(d.markdown.code_border, Color::TRANSPARENT);
    assert_eq!(d.message_markdown.code_border, Color::TRANSPARENT);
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
        // `shadow-message-action/24` and `shadow-destructive/24` over the page.
        (d.composer.send_shadow, d.bg, "#0c1a3a"),
        (d.composer.stop_shadow, d.bg, "#3c1012"),
        (l.composer.send_shadow, l.bg, "#c5d2f3"),
        (l.composer.stop_shadow, l.bg, "#fccacd"),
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
