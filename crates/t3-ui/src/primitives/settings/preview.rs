//! The two drawings the Appearance page shows for a theme: `ThemePreviewCircles.tsx`'s circle
//! and `ThemeWireframe.tsx`'s schematic window. Their colours come flattened from
//! [`crate::palette::PreviewInk`].

use rune::{Color, El, Icon, Shadow, Shape, ShapeGradient, canvas, el, icon, row};

use super::themes::{Appearance, ThemeSwatch, colors_of};
use crate::Palette;
use crate::palette::ThemePreviewColors;

/// `ThemePreviewCircle` inside its 68 pt button slot: a 56 pt circle whose blurred gradient
/// becomes layered shapes here (Rune has no gradient blur, so the accent and message-action
/// glows are radial gradients at the same centres and radii). `picked` adds the inset
/// `--ring` stroke and the sun/moon badge.
pub fn theme_preview_button(
    p: &Palette,
    theme: &ThemeSwatch,
    appearance: Appearance,
    picked: bool,
) -> El {
    let colors = colors_of(theme, appearance);
    let mode = match appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    let mut button = row()
        .key(format!("settings-theme/{}/{mode}", theme.id))
        .role("img")
        .label(format!("{} {mode} preview", theme.label))
        .size(68.0, 68.0)
        .shrink()
        .center()
        .child(preview_circle(p, colors, appearance));
    if picked {
        button = button.child(
            el()
                .key(format!("settings-theme/{}/{mode}/ring", theme.id))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(34.0)
                .border(2.0, p.primary)
                .border_layout(),
        );
        let badge_icon = if appearance.dark() { &MOON } else { &SUN };
        let mut badge = row()
            .key(format!("settings-theme/{}/{mode}/badge", theme.id))
            .pin(None, None, Some(-2.0), Some(-2.0))
            .size(20.0, 20.0)
            .radius(10.0)
            .fill(p.bg)
            .border(1.0, p.border_70)
            .border_layout()
            .center();
        // `--ring` has no palette token; the primary focus colour is the closest.
        // TODO(t3-ui): a `--ring` palette token.
        badge = badge.child(icon(badge_icon, 12.0).color(p.fg));
        button = button.child(badge);
    }
    button
}

/// A `size-14` theme preview circle.
fn preview_circle(p: &Palette, colors: &ThemePreviewColors, appearance: Appearance) -> El {
    let spec = preview_spec(appearance);
    let base = colors.circle_base(appearance.dark());
    let accent = ShapeGradient::radial(
        spec.accent_center,
        spec.radius,
        [
            (0.0, colors.accent),
            (0.28, colors.accent.alpha(spec.accent_middle_opacity)),
            (0.58, Color::TRANSPARENT),
        ],
    );
    let action = ShapeGradient::radial(
        spec.action_center,
        spec.radius,
        [
            (0.0, colors.message_action.alpha(0.45)),
            (0.55, Color::TRANSPARENT),
        ],
    );
    let rect = [0.0, 0.0, 56.0, 56.0];
    let shape = Shape::new()
        .rounded_rect(rect, 28.0, base)
        .rounded_rect_gradient(rect, 28.0, accent)
        .rounded_rect_gradient(rect, 28.0, action);
    let (inset, outer) = if appearance.dark() {
        (Color::WHITE.alpha(0.14), Color::BLACK.alpha(0.18))
    } else {
        (Color::BLACK.alpha(0.10), Color::BLACK.alpha(0.08))
    };
    canvas(shape)
        .key("settings-theme/preview-circle")
        .size(56.0, 56.0)
        .radius(28.0)
        .clip_rounded(28.0)
        .border(2.0, p.bg)
        .border_layout()
        .box_shadow(Shadow {
            spread: 1.0,
            color: inset,
            inset: true,
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            y: 1.0,
            blur: 2.0,
            color: outer,
            ..Shadow::default()
        })
}

/// The geometry `THEME_PREVIEW_RENDER_SPECS` gives each appearance, in 56 pt pixels.
struct PreviewSpec {
    accent_center: [f32; 2],
    action_center: [f32; 2],
    radius: f32,
    /// `accent.middleOpacity`: the accent glow's alpha at its 28% stop.
    accent_middle_opacity: f32,
}

fn preview_spec(appearance: Appearance) -> PreviewSpec {
    if appearance.dark() {
        PreviewSpec {
            accent_center: [0.28 * 56.0, 0.78 * 56.0],
            action_center: [0.82 * 56.0, 0.18 * 56.0],
            radius: 0.58 * 56.0,
            accent_middle_opacity: 0.62,
        }
    } else {
        PreviewSpec {
            accent_center: [0.72 * 56.0, 0.22 * 56.0],
            action_center: [0.18 * 56.0, 0.82 * 56.0],
            radius: 0.58 * 56.0,
            accent_middle_opacity: 0.72,
        }
    }
}

/// `ThemeWireframe`'s panes: one appearance, or the light/dark split "system" shows.
#[derive(Clone, Copy, Debug)]
pub enum WireframePanes<'a> {
    Single(&'a ThemePreviewColors),
    /// Left half light, right half dark, as upstream's clipped panes.
    Split(&'a ThemePreviewColors, &'a ThemePreviewColors),
}

/// `ThemeWireframe`: a schematic chat window in the theme's colours, 140 pt tall on the mode
/// tiles. Drawn as a stretched 100 × 100 shape so the pane fractions scale with the tile.
pub fn wireframe(p: &Palette, key: &str, panes: WireframePanes<'_>) -> El {
    let mut shape = Shape::new();
    match panes {
        WireframePanes::Single(colors) => {
            shape = pane(shape, colors, Clip::Full);
        }
        WireframePanes::Split(light, dark) => {
            shape = pane(shape, light, Clip::Full);
            shape = pane(shape, dark, Clip::Right);
            // Upstream clips the panes 1 px apart, leaving the tile's surface showing through.
            shape = shape.rect([49.6, 0.0, 0.8, 100.0], p.bg);
        }
    }
    canvas(shape.view_box(100.0, 100.0))
        .key(key)
        .w_full()
        .h(140.0)
        .radius(8.0)
        .clip_rounded(8.0)
        .border(1.0, p.border_60)
        .border_layout()
}

/// Which half of a split wireframe a pane draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clip {
    Full,
    Right,
}

/// Keep only the part of `rect` the clip shows; `None` when it falls outside.
fn clipped(rect: [f32; 4], clip: Clip) -> Option<[f32; 4]> {
    match clip {
        Clip::Full => Some(rect),
        Clip::Right => {
            let left = rect[0].max(50.0);
            let right = (rect[0] + rect[2]).min(100.0);
            (right > left).then(|| [left, rect[1], right - left, rect[3]])
        }
    }
}

fn rect(shape: Shape, rect: [f32; 4], radius: f32, color: Color, clip: Clip) -> Shape {
    match clipped(rect, clip) {
        Some(rect) => shape.rounded_rect(rect, radius, color),
        None => shape,
    }
}

/// A 1 pt `<inset ring> + <surface>` pair: the wireframe's boxes draw their border and fill
/// separately, like upstream's `inset 0 0 0 1px`.
fn boxed(
    shape: Shape,
    bounds: [f32; 4],
    radius: f32,
    line: Color,
    fill: Color,
    clip: Clip,
) -> Shape {
    let inner = [bounds[0] + 0.5, bounds[1] + 0.5, bounds[2] - 1.0, bounds[3] - 1.0];
    let shape = rect(shape, bounds, radius, line, clip);
    rect(shape, inner, (radius - 0.5).max(0.0), fill, clip)
}

/// One wireframe pane in `colors`, confined to `clip`.
fn pane(mut s: Shape, c: &ThemePreviewColors, clip: Clip) -> Shape {
    let ink = c.ink();
    let edge = ink.line_on_surface;
    let line = ink.line_on_canvas;

    s = rect(s, [0.0, 0.0, 100.0, 100.0], 0.0, c.canvas, clip);
    s = rect(s, [0.0, 0.0, 22.0, 100.0], 0.0, c.sidebar, clip);

    // Sidebar rows: the selected surface, then two quieter message rows.
    s = boxed(s, [3.0, 8.0, 16.0, 8.0], 3.0, edge, c.surface, clip);
    s = rect(s, [3.0, 22.0, 16.0, 7.0], 3.0, c.accent_surface, clip);
    s = rect(s, [3.0, 32.0, 16.0, 7.0], 3.0, ink.sidebar_rows[0], clip);
    s = rect(s, [3.0, 42.0, 16.0, 7.0], 3.0, ink.sidebar_rows[1], clip);

    // Conversation: the user's message bubble, then two text lines.
    s = rect(s, [48.0, 11.0, 24.0, 9.0], 4.0, c.message_surface, clip);
    s = rect(s, [27.0, 28.0, 34.0, 5.0], 2.0, line, clip);
    s = rect(s, [27.0, 38.0, 26.0, 5.0], 2.0, line, clip);

    // Composer: a surface box with a placeholder pill and the send action.
    s = boxed(s, [26.0, 77.0, 68.0, 15.0], 3.0, edge, c.surface, clip);
    s = rect(s, [28.5, 82.0, 22.0, 4.0], 2.0, ink.placeholder, clip);
    s = rect(s, [83.5, 80.0, 9.0, 9.0], 4.5, c.message_action, clip);

    // Right-hand panel: three rows with a status dot and a label line.
    s = boxed(s, [74.0, 8.0, 21.0, 46.0], 4.0, edge, c.surface, clip);
    for (index, dot) in ink.dots.into_iter().enumerate() {
        let top = 12.6 + index as f32 * 13.8;
        s = rect(s, [76.2, top, 2.4, 2.4], 1.2, dot, clip);
        s = rect(s, [80.2, top + 0.2, 9.3, 2.4], 1.2, edge, clip);
    }
    s
}

/// Lucide `sun`, the light-mode badge.
static SUN: Icon = Icon {
    name: "settings-sun",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="4" stroke="currentColor" stroke-width="2" fill="none"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/>"#,
};

/// Lucide `moon`, the dark-mode badge.
static MOON: Icon = Icon {
    name: "settings-moon",
    view: 24.0,
    body: r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
