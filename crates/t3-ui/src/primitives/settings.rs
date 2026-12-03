//! Settings page layout and the theme cards every Appearance page shares.
//!
//! Ported from `apps/web/src/components/settings/settingsLayout.tsx`,
//! `SettingsGroup.tsx`, `ThemePreviewCircles.tsx` and `ThemeWireframe.tsx` at `UPSTREAM`
//! (T3 Code 23edd5bf83).
//!
//! `page` is `SettingsPageContainer` (the workspace's readable lane inside a scroll viewport);
//! `section`, `group` and `settings_row` are `SettingsSection`, `SettingsGroup` and
//! `SettingsRow`.
//! `reset_button` is `SettingResetButton`. The theme preview pieces (`theme_preview_button`,
//! `wireframe`, [`built_in_themes`]) are the built-in theme data and the two drawings the
//! Appearance page shows for each: the circle uses `ThemePreviewCircles.tsx`, the wireframe
//! `ThemeWireframe.tsx`. They live here rather than in a feature because a colour swatch is UI
//! content the settings pages share, like a palette entry.
//!
//! The web app always sits above Tailwind's `sm:` and `@min-[32rem]/settings-row` container
//! widths on desktop, so the desktop half of each pair applies.

use rune::{
    Color, El, Icon, ScrollSpec, Shadow, Shape, ShapeGradient, TextStyle, canvas, col, el, icon,
    oklch, row, text,
};

use crate::palette::{mix_srgb, over};
use crate::{Palette, type_scale};

/// `WorkspacePageContainer`'s `readable` width: `max-w-4xl`.
pub const READABLE_MAX: f32 = 896.0;
/// `px-5 pt-6 pb-12 sm:px-6`: the desktop inset is 24 on every side but the bottom's 48.
const INSET_X: f32 = 24.0;
const INSET_TOP: f32 = 24.0;
const INSET_BOTTOM: f32 = 48.0;
/// `gap-6` between sections in `SettingsPageContainer`.
const SECTION_GAP: f32 = 24.0;

/// `SettingsPageContainer`: a vertical scroll viewport holding the centred readable lane.
pub fn page(key: &str, children: Vec<El>) -> El {
    let mut lane = col()
        .key(format!("{key}/lane"))
        .w_full()
        .max_w(READABLE_MAX)
        .self_center()
        .gap(SECTION_GAP)
        .px(INSET_X)
        .pt(INSET_TOP)
        .pb(INSET_BOTTOM);
    for child in children {
        lane = lane.child(child);
    }
    col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(lane)
}

/// `SettingsSection`'s `variant`. `Grouped` is the bordered card; `Plain` stacks its rows
/// without a surface, which the Appearance page's theme library uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SectionVariant {
    #[default]
    Grouped,
    Plain,
}

/// `SettingsSection`: an optional heading and a [`SettingsGroup`](group) under it.
pub struct Section<'a> {
    p: &'a Palette,
    key: String,
    title: String,
    hide_title: bool,
    variant: SectionVariant,
    children: Vec<El>,
}

/// Start a `SettingsSection`; `title` is the heading and the section's accessible name.
pub fn section<'a>(p: &'a Palette, key: &str, title: &str) -> Section<'a> {
    Section {
        p,
        key: key.to_owned(),
        title: title.to_owned(),
        hide_title: false,
        variant: SectionVariant::Grouped,
        children: Vec::new(),
    }
}

impl<'a> Section<'a> {
    /// `variant="plain"`: no card surface and no separators, just `space-y-1`.
    pub fn plain(mut self) -> Self {
        self.variant = SectionVariant::Plain;
        self
    }

    /// `hideTitle`: the heading is not drawn (the Appearance page's theme library has its
    /// own "Color scheme" and "Themes" headings); the group keeps it as its accessible name.
    pub fn hide_title(mut self) -> Self {
        self.hide_title = true;
        self
    }

    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    pub fn build(self) -> El {
        let p = self.p;
        let mut section = col()
            .key(self.key.clone())
            .w_full()
            .role("group")
            .label(self.title.clone());
        // `!hideTitle && "space-y-2.5"`.
        if !self.hide_title {
            section = section.gap(10.0).child(
                row()
                    .key(format!("{}/header", self.key))
                    .w_full()
                    .min_h(28.0)
                    .px(16.0)
                    .gap(16.0)
                    .items_start()
                    .child(
                        text(self.title.clone())
                            .key(format!("{}/title", self.key))
                            .role("heading")
                            // TODO(t3-ui): `text-base font-semibold` (16 pt/600); type_scale stops
                            // at 16 pt/400 (`BASE`) and 14 pt/600 (`TITLE`).
                            .font(TextStyle {
                                weight: 600.0,
                                ..type_scale::BASE
                            })
                            .color(p.fg),
                    ),
            );
        }
        // `hideTitle` draws only the group; the heading is not in the visual tree.
        let group = group(p, &format!("{}/group", self.key), self.variant, self.children);
        section.child(group)
    }
}

/// `SettingsGroup`: `grouped` is `rounded-xl border border-border/60 bg-card/40` with dividers
/// between its rows; `plain` is a `space-y-1` stack.
pub fn group(p: &Palette, key: &str, variant: SectionVariant, children: Vec<El>) -> El {
    match variant {
        SectionVariant::Plain => {
            let mut stack = col().key(key).w_full().gap(4.0);
            for child in children {
                stack = stack.child(child);
            }
            stack
        }
        SectionVariant::Grouped => {
            // `bg-card/40` over the page and the 1 pt `border-border/60` around it.
            let fill = over(p.bg, p.card, 0.4);
            let border = over(p.bg, p.border, 0.6);
            let mut stack = col()
                .key(key)
                .w_full()
                .radius(12.0)
                .fill(fill)
                .border(1.0, border)
                .border_layout();
            for (index, child) in children.into_iter().enumerate() {
                if index > 0 {
                    // `*:not-first:border-t *:not-first:border-border/50`.
                    stack = stack.child(
                        el()
                            .key(format!("{key}/divider/{index}"))
                            .w_full()
                            .h(1.0)
                            .fill(over(fill, p.border, 0.5)),
                    );
                }
                stack = stack.child(child);
            }
            stack
        }
    }
}

/// `SettingsRow`: a title and description on the left, `control` on the right, at the desktop
/// container width. `reset` sits after the title; `children` draw under both columns.
pub struct Row<'a> {
    p: &'a Palette,
    key: String,
    title: String,
    description: Option<String>,
    control: Option<El>,
    reset: Option<El>,
    children: Option<El>,
}

/// Start a `SettingsRow`.
pub fn settings_row<'a>(p: &'a Palette, key: &str, title: impl Into<String>) -> Row<'a> {
    Row {
        p,
        key: key.to_owned(),
        title: title.into(),
        description: None,
        control: None,
        reset: None,
        children: None,
    }
}

impl<'a> Row<'a> {
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The right-hand control, `flex w-full min-w-0 shrink-0 items-center gap-2` and end-justified.
    pub fn control(mut self, control: El) -> Self {
        self.control = Some(control);
        self
    }

    /// A [`reset_button`], shown next to the title when the value differs from its default.
    pub fn reset(mut self, reset: El) -> Self {
        self.reset = Some(reset);
        self
    }

    /// Content below the two columns (`SettingsRow`'s `children`).
    pub fn children(mut self, children: El) -> Self {
        self.children = Some(children);
        self
    }

    pub fn build(self) -> El {
        let p = self.p;
        let mut title_row = row()
            .key(format!("{}/title", self.key))
            .min_h(20.0)
            .gap(6.0)
            .center_y()
            .child(
                text(self.title)
                    .key(format!("{}/title/text", self.key))
                    .role("heading")
                    .font(type_scale::SM_MEDIUM)
                    .color(p.fg),
            );
        if let Some(reset) = self.reset {
            title_row = title_row.child(reset);
        }

        let mut left = col()
            .key(format!("{}/text", self.key))
            .grow(1.0)
            .min_w(0.0)
            .gap(4.0)
            .child(title_row);
        if let Some(description) = self.description {
            left = left.child(
                text(description)
                    .key(format!("{}/description", self.key))
                    .max_w(672.0)
                    // `text-xs leading-normal`: 12 pt on a 1.5 line height.
                    .font(type_scale::XS.lh(18.0))
                    .color(p.muted_fg),
            );
        }

        let mut layout = row()
            .w_full()
            .gap(32.0)
            .center_y()
            .child(left);
        if let Some(control) = self.control {
            layout = layout.child(
                row()
                    .key(format!("{}/control", self.key))
                    .min_w(0.0)
                    .shrink()
                    .gap(8.0)
                    .center_y()
                    .justify_end()
                    .child(control),
            );
        }

        match self.children {
            Some(children) => {
                let layout_key = format!("{}/layout", self.key);
                col()
                    .key(self.key)
                    .w_full()
                    .px(16.0)
                    .pt(12.0)
                    .pb(4.0)
                    .child(layout.key(layout_key))
                    .child(children)
            }
            None => layout.key(self.key).px(16.0).py(12.0),
        }
    }
}

/// `SettingResetButton`: a 20 pt ghost icon button with lucide `undo-2`, muted until hovered.
/// Add the action with `.on_press(..)`; `label` is its accessible name.
pub fn reset_button(p: &Palette, label: &str) -> El {
    el()
        .key(format!("settings-reset/{label}"))
        .role("button")
        .label(label)
        .focusable(true)
        .size(20.0, 20.0)
        .radius(4.0)
        .center()
        .hover_group()
        .hover_fill(p.accent)
        .press_fill(p.accent)
        .child(
            icon(&UNDO_2, 12.0)
                .color(p.muted_fg)
                .group_color(p.fg),
        )
}

/// Which of the two built-in appearances a preview draws, as upstream's `ThemeAppearance`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    fn dark(self) -> bool {
        matches!(self, Appearance::Dark)
    }
}

/// The seven colour roles `ThemeCards` preview, from a theme's `ThemeColors`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemePreviewColors {
    pub canvas: Color,
    pub sidebar: Color,
    pub surface: Color,
    pub accent_surface: Color,
    pub accent: Color,
    pub message_surface: Color,
    pub message_action: Color,
}

/// One built-in theme and both appearances it is defined for, as `ThemeLibrary` lists it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeSwatch {
    pub id: &'static str,
    pub label: &'static str,
    pub light: ThemePreviewColors,
    pub dark: ThemePreviewColors,
}

fn hex(value: &str) -> Color {
    rune::color::hex(value).expect("built-in theme hex is valid")
}

/// `[canvas, sidebar, surface, accentSurface, accent, messageSurface, messageAction]`.
macro_rules! theme_colors {
    ($($l:literal, $c:literal, $h:literal);+ $(;)?) => {
        [$(oklch($l, $c, $h)),+]
    };
}

/// The built-in themes, in `ThemeSettings.tsx`'s order: the standard card, then
/// `MAINTAINER_THEMES` (`T3_CHAT_THEME`, `GROVE_THEME`, `OCEAN_THEME`, `EMBER_THEME`,
/// `IRIS_THEME`) from `themePalettes.ts`.
pub fn built_in_themes() -> &'static [ThemeSwatch] {
    use std::sync::OnceLock;
    static THEMES: OnceLock<Vec<ThemeSwatch>> = OnceLock::new();
    THEMES.get_or_init(|| {
        vec![
            // `STANDARD_THEME_PREVIEW_COLORS` in `themePreview.ts` plus `index.css`'s
            // standard surfaces.
            swatch(
                "default",
                "T3 Code",
                [
                    hex("#fcfcfc"),
                    hex("#fafafa"),
                    hex("#ffffff"),
                    hex("#f4f4f5"),
                    hex("#f4f4f5"),
                    hex("#e4e4e7"),
                    hex("#4f46e5"),
                ],
                [
                    hex("#0a0a0a"),
                    hex("#0f0f10"),
                    hex("#121212"),
                    hex("#27272a"),
                    hex("#1c1c1f"),
                    hex("#27272a"),
                    hex("#8b9cff"),
                ],
            ),
            swatch(
                "t3-chat",
                "T3 Chat",
                theme_colors![0.982446, 0.010114, 325.653; 0.928886, 0.031178, 322.592; 0.971835, 0.012884, 321.894; 0.939552, 0.024286, 321.664; 0.591646, 0.217985, 0.584; 0.926746, 0.037898, 332.6; 0.591646, 0.217985, 0.584],
                theme_colors![0.22813, 0.020366, 307.469; 0.185778, 0.019368, 322.159; 0.267101, 0.02016, 311.799; 0.364912, 0.050794, 308.491; 0.460685, 0.185347, 4.099; 0.273791, 0.025541, 309.079; 0.460685, 0.185347, 4.099],
            ),
            swatch(
                "grove",
                "Grove",
                theme_colors![0.972369, 0.005497, 157.15; 0.936464, 0.014601, 163.554; 0.972369, 0.005497, 157.15; 0.909438, 0.021521, 164.612; 0.523295, 0.112292, 158.089; 0.891377, 0.026164, 164.929; 0.535028, 0.106403, 77.549],
                theme_colors![0.260865, 0.02152, 162.75; 0.309925, 0.032827, 160.944; 0.260865, 0.02152, 162.75; 0.437021, 0.060312, 158.962; 0.796228, 0.133058, 157.319; 0.470111, 0.067221, 158.676; 0.791603, 0.129713, 83.299],
            ),
            swatch(
                "ocean",
                "Ocean",
                theme_colors![0.974199, 0.002856, 241.597; 0.939254, 0.01193, 241.729; 0.974199, 0.002856, 241.597; 0.91295, 0.018827, 241.836; 0.536684, 0.120219, 247.01; 0.895373, 0.023469, 241.913; 0.493961, 0.08175, 201.584],
                theme_colors![0.242641, 0.024125, 250.573; 0.290387, 0.032043, 247.274; 0.242641, 0.024125, 250.573; 0.413315, 0.051874, 243.855; 0.758933, 0.105833, 241.548; 0.445224, 0.056936, 243.413; 0.793363, 0.105022, 199.893],
            ),
            swatch(
                "ember",
                "Ember",
                theme_colors![0.976527, 0.002685, 60.725; 0.942267, 0.01151, 50.785; 0.976527, 0.002685, 60.725; 0.916502, 0.01832, 49.597; 0.552831, 0.129438, 44.656; 0.899296, 0.022939, 49.163; 0.516323, 0.161628, 24.82],
                theme_colors![0.245899, 0.019144, 42.044; 0.293349, 0.029554, 46.882; 0.245899, 0.019144, 42.044; 0.416048, 0.055354, 50.484; 0.762174, 0.124117, 52.082; 0.447961, 0.061874, 50.849; 0.747955, 0.135578, 29.432],
            ),
            swatch(
                "iris",
                "Iris",
                theme_colors![0.976531, 0.003855, 303.226; 0.941387, 0.014687, 300.474; 0.976531, 0.003855, 303.226; 0.914882, 0.022965, 299.986; 0.525348, 0.15373, 294.176; 0.897143, 0.028558, 299.758; 0.516084, 0.185229, 340.776],
                theme_colors![0.225975, 0.031062, 293.741; 0.266743, 0.044689, 294.138; 0.225975, 0.031062, 293.741; 0.372436, 0.07841, 294.204; 0.671712, 0.169136, 293.929; 0.399975, 0.086965, 294.177; 0.789904, 0.130063, 337.621],
            ),
        ]
    })
}

/// A built-in theme from its seven role colours in each appearance.
fn swatch(id: &'static str, label: &'static str, light: [Color; 7], dark: [Color; 7]) -> ThemeSwatch {
    let make = |colors: [Color; 7]| {
        let [canvas, sidebar, surface, accent_surface, accent, message_surface, message_action] =
            colors;
        ThemePreviewColors {
            canvas,
            sidebar,
            surface,
            accent_surface,
            accent,
            message_surface,
            message_action,
        }
    };
    ThemeSwatch {
        id,
        label,
        light: make(light),
        dark: make(dark),
    }
}

/// The role colours for `appearance` on `theme`.
pub fn colors_of(theme: &ThemeSwatch, appearance: Appearance) -> &ThemePreviewColors {
    match appearance {
        Appearance::Light => &theme.light,
        Appearance::Dark => &theme.dark,
    }
}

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
            .border(1.0, over(p.bg, p.border, 0.7))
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
    let base = mix_srgb(
        colors.canvas,
        if appearance.dark() { hex("#09090b") } else { Color::WHITE },
        0.2,
    );
    let accent = ShapeGradient::radial(
        spec.accent_center,
        spec.radius,
        [
            (0.0, colors.accent),
            (0.28, colors.accent.alpha(0.72)),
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
}

fn preview_spec(appearance: Appearance) -> PreviewSpec {
    if appearance.dark() {
        PreviewSpec {
            accent_center: [0.28 * 56.0, 0.78 * 56.0],
            action_center: [0.82 * 56.0, 0.18 * 56.0],
            radius: 0.58 * 56.0,
        }
    } else {
        PreviewSpec {
            accent_center: [0.72 * 56.0, 0.22 * 56.0],
            action_center: [0.18 * 56.0, 0.82 * 56.0],
            radius: 0.58 * 56.0,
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
            shape = pane(shape, p, colors, Clip::Full);
        }
        WireframePanes::Split(light, dark) => {
            shape = pane(shape, p, light, Clip::Full);
            shape = pane(shape, p, dark, Clip::Right);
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
        .border(1.0, over(p.bg, p.border, 0.6))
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
fn pane(mut s: Shape, p: &Palette, c: &ThemePreviewColors, clip: Clip) -> Shape {
    let line = over(c.canvas, p.muted_fg, 0.25);
    let soft = |alpha: f32| over(c.canvas, c.message_surface, alpha);

    s = rect(s, [0.0, 0.0, 100.0, 100.0], 0.0, c.canvas, clip);
    s = rect(s, [0.0, 0.0, 22.0, 100.0], 0.0, c.sidebar, clip);

    // Sidebar rows: the selected surface, then two quieter message rows.
    s = boxed(s, [3.0, 8.0, 16.0, 8.0], 3.0, line, c.surface, clip);
    s = rect(s, [3.0, 22.0, 16.0, 7.0], 3.0, c.accent_surface, clip);
    s = rect(s, [3.0, 32.0, 16.0, 7.0], 3.0, soft(0.7), clip);
    s = rect(s, [3.0, 42.0, 16.0, 7.0], 3.0, soft(0.5), clip);

    // Conversation: the user's message bubble, then two text lines.
    s = rect(s, [48.0, 11.0, 24.0, 9.0], 4.0, c.message_surface, clip);
    s = rect(s, [27.0, 28.0, 34.0, 5.0], 2.0, line, clip);
    s = rect(s, [27.0, 38.0, 26.0, 5.0], 2.0, line, clip);

    // Composer: a surface box with a placeholder pill and the send action.
    s = boxed(s, [26.0, 77.0, 68.0, 15.0], 3.0, line, c.surface, clip);
    s = rect(s, [28.5, 82.0, 22.0, 4.0], 2.0, over(c.surface, line, 0.7), clip);
    s = rect(s, [83.5, 80.0, 9.0, 9.0], 4.5, c.message_action, clip);

    // Right-hand panel: three rows with a status dot and a label line.
    s = boxed(s, [74.0, 8.0, 21.0, 46.0], 4.0, line, c.surface, clip);
    let success = hex("#34d399");
    let warning = hex("#fbbf24");
    for (index, dot) in [success, c.message_action, warning].into_iter().enumerate() {
        let top = 12.6 + index as f32 * 13.8;
        s = rect(s, [76.2, top, 2.4, 2.4], 1.2, over(c.surface, dot, 0.55), clip);
        s = rect(s, [80.2, top + 0.2, 9.3, 2.4], 1.2, line, clip);
    }
    s
}

/// Lucide `undo-2`, the reset affordance.
static UNDO_2: Icon = Icon {
    name: "settings-undo-2",
    view: 24.0,
    body: r#"<path d="M9 14 4 9l5-5" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5v0a5.5 5.5 0 0 1-5.5 5.5H11" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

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

/// The layout pieces and theme swatches side by side.
pub fn story(p: &Palette) -> El {
    let themes = built_in_themes();
    let swatches = row()
        .gap(20.0)
        .center_y()
        .child(theme_preview_button(p, &themes[0], Appearance::Light, true))
        .child(theme_preview_button(p, &themes[0], Appearance::Dark, true))
        .child(
            col()
                .w(300.0)
                .child(wireframe(
                    p,
                    "settings/story/wireframe",
                    WireframePanes::Split(&themes[0].light, &themes[0].dark),
                )),
        )
        .child(
            col()
                .w(300.0)
                .child(wireframe(
                    p,
                    "settings/story/wireframe-single",
                    WireframePanes::Single(&themes[2].dark),
                )),
        );

    let grouped = section(p, "settings/story/grouped", "Interface")
        .child(
            settings_row(p, "settings/story/grouped/row", "Color scheme")
                .description("Adjust the contrast of colors and borders across the interface.")
                .reset(reset_button(p, "Reset contrast to default"))
                .control(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(text("100%").font(type_scale::XS_MEDIUM).color(p.fg)),
                )
                .build(),
        )
        .child(
            settings_row(p, "settings/story/grouped/row-2", "Glass opacity")
                .description("Higher values make menus, dialogs, and the composer more solid.")
                .control(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(text("80%").font(type_scale::XS_MEDIUM).color(p.fg)),
                )
                .build(),
        )
        .build();

    let plain = section(p, "settings/story/plain", "Colors & themes")
        .plain()
        .hide_title()
        .child(swatches)
        .build();

    col()
        .gap(20.0)
        .child(grouped)
        .child(plain)
}
