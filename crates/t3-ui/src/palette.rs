//! Semantic colours, named as the web app's CSS variables (`--background` is `bg`, and so on).
//! Source: upstream `apps/web/src/index.css`, `:root` (light), its `@variant dark`, and the
//! `[data-app-sidebar]` block, which re-themes everything inside the sidebar.
//!
//! The dark theme defines its fills as white at a few percent (`--alpha(white / 4%)`). A browser
//! blends those in sRGB; Rune blends in linear light, where 4% white over black comes out far
//! brighter. So every translucent CSS *fill* here is flattened onto the surface it sits on, as
//! Chromium paints it ([`over`]): opaque, so it draws the same in either blend mode. Shadows keep
//! their alpha: a shadow is not a fill on one known surface, and it has to fade through the
//! backdrop. Checked against captures of the web app (`parity/`).
//!
//! The colours a theme preview paints over a theme's own colours are in [`preview`].

use rune::Color;
use rune::color::{srgb_decode, srgb_encode};

pub mod preview;
pub mod surfaces;

pub use preview::{PreviewInk, ThemePreviewColors};
pub use surfaces::{
    ComposerColors, DetailsColors, FieldColors, FieldRing, GlassColors, MarkdownColors, ModelPickerColors,
};

/// A project icon colour from `apps/web/src/projectIconColors.ts`: the text colour and the
/// `currentColor 14%` monogram tile behind it.
#[derive(Clone, Copy, Debug)]
pub struct ProjectColor {
    /// `text-{name}-600` in light, `text-{name}-400` in dark.
    pub fg: Color,
    /// The tile: the text colour at 14% over the sidebar, as Chromium paints it.
    pub tile: Color,
}

/// A sidebar outside `[data-app-sidebar]` (Settings' nav): upstream's root `--sidebar*` tokens,
/// whose surface is `--card` in dark rather than the app sidebar's true black.
#[derive(Clone, Copy, Debug)]
pub struct RootSidebar {
    pub bg: Color,
    pub row_hover: Color,
    pub row_active: Color,
    pub row_selected: Color,
    /// `--sidebar-muted-foreground`.
    pub muted_fg: Color,
    /// `--sidebar-icon-color`: sidebar-muted-foreground at 85% over this sidebar.
    pub icon: Color,
    /// `--secondary-label` in this subtree (the root one, not the app sidebar's #8f8f8f).
    pub secondary_label: Color,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Whether this is the dark theme. Replaces the old `bg == black` guess.
    pub dark: bool,
    pub bg: Color,
    pub fg: Color,
    pub card: Color,
    pub popover: Color,
    pub primary: Color,
    pub primary_fg: Color,
    pub secondary: Color,
    pub secondary_fg: Color,
    pub muted: Color,
    pub muted_fg: Color,
    pub accent: Color,
    pub accent_fg: Color,
    pub border: Color,
    pub input: Color,
    /// `--secondary-label`: row metadata one step below the foreground.
    pub secondary_label: Color,
    pub destructive: Color,
    /// `--destructive-foreground` (= `--error-foreground`).
    pub destructive_fg: Color,
    /// `--message-surface`: the user message bubble.
    pub message: Color,
    /// `--info` / `--info-foreground`: Working, the snooze time, links.
    pub info: Color,
    pub info_fg: Color,
    /// `--success` / `--success-foreground`: Done.
    pub success: Color,
    pub success_fg: Color,
    /// `--warning` / `--warning-foreground`: Approval, Woke, Limited.
    pub warning: Color,
    pub warning_fg: Color,
    /// `--error` / `--error-foreground`: Failed.
    pub error: Color,
    pub error_fg: Color,
    /// `--guest` / `--guest-foreground`: a guest's message waits for the owner.
    pub guest: Color,
    pub guest_fg: Color,
    /// The indigo the Input status reads in (`text-indigo-600 dark:text-indigo-300`); upstream
    /// picks it from Tailwind rather than a semantic token.
    pub indigo: Color,
    /// Claude's brand mark: `#d97757` from upstream's `ClaudeAI` logo.
    pub provider_claude: Color,
    /// `--ring`: the focus ring (`--primary` today).
    pub ring: Color,
    /// `ring/70` flattened over the sidebar: the search field's focus-within ring.
    pub sidebar_ring: Color,
    /// `--sidebar-icon-color`: sidebar-muted-foreground at 85% over the app sidebar.
    pub sidebar_icon: Color,
    /// The app sidebar's `--secondary-label` (#8f8f8f in dark).
    pub sidebar_secondary_label: Color,
    /// The app sidebar's surface, `bg-sidebar surface-grain` (`components/ui/sidebar.tsx`):
    /// `--sidebar` (`[data-app-sidebar]`: `var(--card)` = `#000` in dark, `zinc-50` in light)
    /// under the `--surface-grain` tile (an `feTurbulence` fractal noise at `opacity='0.035'`,
    /// `index.css`). Rune paints no noise, so this is the tile's mean as Chromium paints it:
    /// 3.79 over `#000`, 248.80 over `#fafafa`. The rows' translucent fills are mixed over the
    /// `--sidebar` token itself (`sidebar_row_*`), as they were checked.
    pub sidebar: Color,
    pub sidebar_fg: Color,
    pub sidebar_muted_fg: Color,
    pub sidebar_border: Color,
    pub sidebar_row_hover: Color,
    /// The open thread's row (`--sidebar-row-active`).
    pub sidebar_row_active: Color,
    /// A row picked in a multi-selection (`--sidebar-row-selected`).
    pub sidebar_row_selected: Color,
    /// The inset ring on active and selected rows (`light:ring-sidebar-border/70`); transparent
    /// in dark.
    pub sidebar_row_ring: Color,
    /// Root `--sidebar*` tokens, for a sidebar outside the app sidebar.
    pub root_sidebar: RootSidebar,
    /// `dark:bg-input/32` flattened onto the page. Light is the page itself.
    pub input_32: Color,
    /// `dark:bg-input/48` flattened onto the page (an outline badge under the pointer).
    pub input_48: Color,
    /// `dark:bg-input/64` flattened onto the page (an outline button under the pointer).
    pub input_64: Color,
    /// `--border` flattened over `card`.
    pub card_border: Color,
    /// The 1 px inner edge on a card (`black/4%` light, `white/6%` dark), flattened over `card`.
    pub card_edge: Color,
    /// The inner edge on a control's dark `input/32` field (`white/6%`).
    pub control_edge: Color,
    /// `bg-card/40` over the page: a grouped settings section (`SettingsGroup`).
    pub card_40: Color,
    /// `bg-card/60` over the page: a theme card and an Appearance mode tile at rest.
    pub card_60: Color,
    /// `border-border/50` over [`Self::card_40`]: the divider between a settings group's rows.
    pub card_40_divider: Color,
    /// `bg-accent/10` over the page: an Appearance mode tile under the pointer.
    pub accent_10: Color,
    /// `bg-accent/30` over the page: the picked Appearance mode tile.
    pub accent_30: Color,
    /// `border-border/60` over the page: a settings group's edge, and `ThemeWireframe`'s.
    pub border_60: Color,
    /// `border-border/70` over the page: theme cards, mode tiles and the picked-theme badge.
    pub border_70: Color,
    /// `dropdown-glass`'s fill: `--popover` at 83.6% over the page.
    pub dropdown_glass: Color,
    /// `dialog-backdrop`: the background at 60% (light) / 64% (dark).
    pub dialog_backdrop: Color,
    /// `DIALOG_MEDIA_BACKDROP_CLASS`: `bg-black/75`.
    pub media_backdrop: Color,
    /// Tailwind `shadow-xs/5` and `shadow-sm/5` (5% black).
    pub shadow_xs: Color,
    pub shadow_sm: Color,
    /// Tailwind `shadow-xl` (`shadow-black/25`): toasts, glass tooltips.
    pub shadow_xl: Color,
    /// Tailwind `shadow-2xl/40`: the settings modal.
    pub shadow_modal: Color,
    /// `dialog-glass`: `black/65%` light, `black/90%` dark.
    pub shadow_dialog: Color,
    /// `dropdown-glass`: `black/55%` light, `black/80%` dark.
    pub shadow_menu: Color,
    /// `dialog-glass`'s dark `inset 0 1px white/4%`, flattened over the card.
    pub dialog_inset: Color,
    /// `--inset-shadow-control-highlight: 0 1px rgb(255 255 255 / 16%)`: the top edge of a
    /// filled button.
    pub control_highlight: Color,
    /// Chromium's native checkbox accent (an unchecked `accent-color: auto` box painted
    /// `#0075ff`), same in both themes.
    pub native_checkbox: Color,
    /// `projectIconColors.ts`, in its own order (`gray`, `red`, … `rose`).
    pub project_colors: [ProjectColor; PROJECT_COLOR_COUNT],
    /// A dialog footer: `bg-muted/72` over the page (the `dialog-glass` it sits in is the page
    /// colour at 80%).
    pub dialog_footer: Color,
    /// `--warning-surface` over the page: `color-mix(in srgb, var(--warning) 8%, transparent)`,
    /// 16% in dark. A pending approval's row.
    pub warning_surface: Color,
    /// Text fields' focus and invalid states, and their other tints.
    pub field: FieldColors,
    /// What sits on [`Self::dropdown_glass`].
    pub glass: GlassColors,
    /// The thread details card's rows and rules.
    pub details: DetailsColors,
    /// `--diff-addition-foreground`: `light-dark(emerald-700, emerald-400)`, the added-lines
    /// count.
    pub diff_addition_fg: Color,
    /// `--diff-deletion-foreground`: `light-dark(red-700, red-400)`, the removed-lines count.
    pub diff_deletion_fg: Color,
    /// The composer card and its buttons.
    pub composer: ComposerColors,
    /// The composer's model picker.
    pub model_picker: ModelPickerColors,
    /// `.chat-markdown` in an assistant message, on the page.
    pub markdown: MarkdownColors,
    /// `.chat-markdown` in the user bubble (`--message-surface`).
    pub message_markdown: MarkdownColors,
}

/// The number of colours in `PROJECT_ICON_COLORS`.
pub const PROJECT_COLOR_COUNT: usize = 18;

fn c(hex: &str) -> Color {
    rune::color::hex(hex).expect("palette hex is valid")
}

/// `c` at opacity `a` over the opaque `bg`, as Chromium paints it in sRGB: Skia keeps the alpha
/// in 8 bits, premultiplies the colour into 8 bits, adds the backdrop's share and rounds. Opaque,
/// so it paints the same in linear and sRGB blending. Use it for any CSS `x / N%` fill on a
/// known surface.
fn over(bg: Color, c: Color, a: f32) -> Color {
    let a = (a * 255.0).round() / 255.0;
    let m = |b: f32, f: f32| {
        srgb_decode(
            ((a * srgb_encode(f) * 255.0).round() + (1.0 - a) * srgb_encode(b) * 255.0).round()
                / 255.0,
        )
    };
    Color {
        r: m(bg.r, c.r),
        g: m(bg.g, c.g),
        b: m(bg.b, c.b),
        a: 1.0,
    }
}

/// CSS `color-mix(in srgb, a (1-t), b t)` of two opaque colours.
fn mix_srgb(a: Color, b: Color, t: f32) -> Color {
    let m = |x: f32, y: f32| {
        srgb_decode((((1.0 - t) * srgb_encode(x) + t * srgb_encode(y)) * 255.0).round() / 255.0)
    };
    Color {
        r: m(a.r, b.r),
        g: m(a.g, b.g),
        b: m(a.b, b.b),
        a: 1.0,
    }
}

/// Tailwind v4 steps the CSS references, as Tailwind defines them (`--color-zinc-25` is T3's own).
mod tw {
    use rune::{Color, oklch};
    pub fn zinc_25() -> Color {
        oklch(0.992, 0.0, 0.0)
    }
    pub fn zinc_50() -> Color {
        oklch(0.985, 0.0, 0.0)
    }
    pub fn zinc_100() -> Color {
        oklch(0.967, 0.001, 286.375)
    }
    pub fn zinc_200() -> Color {
        oklch(0.92, 0.004, 286.32)
    }
    pub fn zinc_300() -> Color {
        oklch(0.871, 0.006, 286.286)
    }
    pub fn zinc_500() -> Color {
        oklch(0.552, 0.016, 285.938)
    }
    pub fn zinc_800() -> Color {
        oklch(0.274, 0.006, 286.033)
    }
    pub fn zinc_900() -> Color {
        oklch(0.21, 0.006, 285.885)
    }
    pub fn neutral_100() -> Color {
        oklch(0.97, 0.0, 0.0)
    }
    pub fn neutral_400() -> Color {
        oklch(0.708, 0.0, 0.0)
    }
    pub fn neutral_950() -> Color {
        oklch(0.145, 0.0, 0.0)
    }
    pub fn red_500() -> Color {
        oklch(0.637, 0.237, 25.331)
    }
}

/// `projectIconColors.ts` order: (name, `text-{name}-600` light, `text-{name}-400` dark).
const PROJECT_FG: [(&str, &str, &str); PROJECT_COLOR_COUNT] = [
    ("gray", "#4a5565", "#99a1af"),
    ("red", "#e7000b", "#ff6467"),
    ("orange", "#f54a00", "#ff8904"),
    ("amber", "#e17100", "#ffb900"),
    ("yellow", "#d08700", "#fdc700"),
    ("lime", "#5ea500", "#9ae600"),
    ("green", "#00a63e", "#05df72"),
    ("emerald", "#009966", "#00d492"),
    ("teal", "#009689", "#00d5be"),
    ("cyan", "#0092b8", "#00d3f3"),
    ("sky", "#0084d1", "#00bcff"),
    ("blue", "#155dfc", "#50a2ff"),
    ("indigo", "#4f39f6", "#7c86ff"),
    ("violet", "#7f22fe", "#a684ff"),
    ("purple", "#9810fa", "#c27aff"),
    ("fuchsia", "#c800de", "#ed6aff"),
    ("pink", "#e60076", "#fb64b6"),
    ("rose", "#ec003f", "#ff637e"),
];

/// The same order: (`color-mix(currentColor 14%, sidebar)` light, dark). Chromium resolves the
/// 14% mix in colour floats, so the visible 8-bit pixels are kept rather than re-derived from the
/// rounded text colour.
const PROJECT_TILE: [(&str, &str, &str); PROJECT_COLOR_COUNT] = [
    ("gray", "#e1e3e5", "#151718"),
    ("red", "#f7d4d9", "#240e0e"),
    ("orange", "#f9e1d1", "#241301"),
    ("amber", "#f7e7d1", "#241a00"),
    ("yellow", "#f4ead1", "#231c00"),
    ("lime", "#e4eed1", "#162000"),
    ("green", "#d1eee0", "#011f10"),
    ("emerald", "#d1ece5", "#001e14"),
    ("teal", "#d1ecea", "#001e1b"),
    ("cyan", "#d1ebf1", "#001e22"),
    ("sky", "#d1e9f4", "#001a24"),
    ("blue", "#dae4fa", "#0b1724"),
    ("indigo", "#e2dff9", "#111324"),
    ("violet", "#e9dcfb", "#171224"),
    ("purple", "#ecd9fa", "#1b1125"),
    ("fuchsia", "#f3d3f6", "#210f24"),
    ("pink", "#f7d4e8", "#230e19"),
    ("rose", "#f8d2e0", "#240e12"),
];

fn project_colors(dark: bool) -> [ProjectColor; PROJECT_COLOR_COUNT] {
    std::array::from_fn(|i| {
        let (_, light_fg, dark_fg) = PROJECT_FG[i];
        let (_, light_tile, dark_tile) = PROJECT_TILE[i];
        ProjectColor {
            fg: c(if dark { dark_fg } else { light_fg }),
            tile: c(if dark { dark_tile } else { light_tile }),
        }
    })
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        let bg = Color::BLACK;
        let white = |a: f32| over(bg, Color::WHITE, a);
        // `color-mix(in srgb, neutral-950 97%, white)`
        let card = mix_srgb(tw::neutral_950(), Color::WHITE, 0.03);
        // `[data-app-sidebar]`: `--sidebar` is true black with its own foregrounds, and its
        // rows are its foreground at 8% / 11% / 7%.
        let sidebar = Color::BLACK;
        let sidebar_fg = c("#f1f3f7");
        Palette {
            dark,
            bg,
            fg: tw::neutral_100(),
            card,
            popover: card,
            primary: rune::oklch(0.571, 0.21, 264.0),
            primary_fg: Color::WHITE,
            secondary: white(0.03),
            secondary_fg: tw::neutral_100(),
            muted: white(0.03),
            muted_fg: tw::neutral_400(),
            accent: white(0.04),
            accent_fg: tw::neutral_100(),
            border: white(0.08),
            input: white(0.11),
            secondary_label: c("#a1a1a1"),
            destructive: c("#fb414a"),
            destructive_fg: c("#ff6467"),
            // `color-mix(in srgb, neutral-950 92%, white)`
            message: mix_srgb(tw::neutral_950(), Color::WHITE, 0.08),
            info: c("#2b7fff"),
            info_fg: c("#50a2ff"),
            success: c("#00bc7d"),
            success_fg: c("#00d492"),
            warning: c("#fe9a00"),
            warning_fg: c("#ffb900"),
            error: c("#fb414a"),
            error_fg: c("#ff6467"),
            guest: c("#e12afb"),
            guest_fg: c("#f4a8ff"),
            indigo: c("#a3b3ff"),
            provider_claude: c("#d97757"),
            ring: rune::oklch(0.571, 0.21, 264.0),
            sidebar_ring: c("#244ba9"),
            sidebar_icon: c("#8b8b8b"),
            sidebar_secondary_label: c("#8f8f8f"),
            // `--sidebar` under `surface-grain`.
            sidebar: c("#040404"),
            sidebar_fg,
            sidebar_muted_fg: c("#a3a3a3"),
            sidebar_border: over(sidebar, Color::WHITE, 0.08),
            sidebar_row_hover: over(sidebar, sidebar_fg, 0.08),
            sidebar_row_active: over(sidebar, sidebar_fg, 0.11),
            sidebar_row_selected: over(sidebar, sidebar_fg, 0.07),
            sidebar_row_ring: Color::TRANSPARENT,
            root_sidebar: RootSidebar {
                bg: card,
                row_hover: c("#1a1a1a"),
                row_active: c("#1a1a1a"),
                row_selected: c("#181818"),
                muted_fg: c("#a1a1a1"),
                icon: c("#8b8b8b"),
                secondary_label: c("#a1a1a1"),
            },
            input_32: c("#090909"),
            input_48: c("#0d0d0d"),
            input_64: c("#121212"),
            card_border: c("#232323"),
            card_edge: c("#1f1f1f"),
            control_edge: c("#171717"),
            card_40: c("#070707"),
            card_60: c("#0a0a0a"),
            // `--border` is `white/8%`, so this is white at 4% over `card_40`.
            card_40_divider: c("#111111"),
            accent_10: c("#010101"),
            accent_30: c("#030303"),
            border_60: c("#0c0c0c"),
            border_70: c("#0e0e0e"),
            dropdown_glass: c("#0e0e0e"),
            dialog_backdrop: Color::BLACK.alpha(0.64),
            media_backdrop: Color::BLACK.alpha(0.75),
            shadow_xs: Color::BLACK.alpha(0.05),
            shadow_sm: Color::BLACK.alpha(0.05),
            shadow_xl: Color::BLACK.alpha(0.25),
            shadow_modal: Color::BLACK.alpha(0.40),
            shadow_dialog: Color::BLACK.alpha(0.90),
            shadow_menu: Color::BLACK.alpha(0.80),
            dialog_inset: c("#1a1a1a"),
            control_highlight: Color::WHITE.alpha(0.16),
            native_checkbox: c("#0075ff"),
            project_colors: project_colors(true),
            dialog_footer: c("#060606"),
            warning_surface: c("#291900"),
            field: surfaces::field(true),
            glass: surfaces::glass(true),
            details: surfaces::details(true),
            diff_addition_fg: rune::oklch(0.765, 0.177, 163.223),
            diff_deletion_fg: rune::oklch(0.704, 0.191, 22.216),
            composer: surfaces::composer(true),
            model_picker: surfaces::model_picker(true),
            markdown: surfaces::markdown(true, false),
            message_markdown: surfaces::markdown(true, true),
        }
    } else {
        Palette {
            dark,
            bg: tw::zinc_25(),
            fg: tw::zinc_900(),
            card: Color::WHITE,
            popover: Color::WHITE,
            primary: rune::oklch(0.488, 0.217, 264.0),
            primary_fg: Color::WHITE,
            secondary: tw::zinc_50(),
            secondary_fg: tw::zinc_800(),
            muted: tw::zinc_50(),
            muted_fg: tw::zinc_500(),
            accent: tw::zinc_100(),
            accent_fg: tw::zinc_900(),
            border: tw::zinc_200(),
            input: tw::zinc_300(),
            secondary_label: c("#71717b"),
            destructive: tw::red_500(),
            destructive_fg: c("#c10007"),
            // `color-mix(in srgb, zinc-200 55%, zinc-100)`
            message: mix_srgb(tw::zinc_200(), tw::zinc_100(), 0.45),
            info: c("#2b7fff"),
            info_fg: c("#1447e6"),
            success: c("#00bc7d"),
            success_fg: c("#007a55"),
            warning: c("#fe9a00"),
            warning_fg: c("#bb4d00"),
            error: tw::red_500(),
            error_fg: c("#c10007"),
            guest: c("#e12afb"),
            guest_fg: c("#c800de"),
            indigo: c("#4f39f6"),
            provider_claude: c("#d97757"),
            ring: rune::oklch(0.488, 0.217, 264.0),
            sidebar_ring: c("#5e82e2"),
            sidebar_icon: c("#85868e"),
            sidebar_secondary_label: c("#71717b"),
            // `--sidebar` (zinc-50) under `surface-grain`.
            sidebar: c("#f9f9f9"),
            sidebar_fg: tw::zinc_900(),
            sidebar_muted_fg: tw::zinc_500(),
            sidebar_border: tw::zinc_200(),
            sidebar_row_hover: tw::zinc_25(),
            sidebar_row_active: Color::WHITE,
            sidebar_row_selected: Color::WHITE,
            sidebar_row_ring: over(Color::WHITE, tw::zinc_200(), 0.7),
            root_sidebar: RootSidebar {
                bg: tw::zinc_50(),
                row_hover: tw::zinc_25(),
                row_active: Color::WHITE,
                row_selected: Color::WHITE,
                muted_fg: c("#71717b"),
                icon: c("#85868e"),
                secondary_label: c("#71717b"),
            },
            input_32: tw::zinc_25(),
            input_48: tw::zinc_25(),
            input_64: tw::zinc_25(),
            card_border: tw::zinc_200(),
            card_edge: c("#f5f5f5"),
            control_edge: c("#f2f2f2"),
            card_40: c("#fdfdfd"),
            card_60: c("#fefefe"),
            card_40_divider: c("#f0f0f2"),
            accent_10: c("#fbfbfb"),
            accent_30: c("#fafafa"),
            border_60: c("#eeeef0"),
            border_70: c("#ebebed"),
            dropdown_glass: Color::WHITE,
            dialog_backdrop: tw::zinc_25().alpha(0.60),
            media_backdrop: Color::BLACK.alpha(0.75),
            shadow_xs: Color::BLACK.alpha(0.05),
            shadow_sm: Color::BLACK.alpha(0.05),
            shadow_xl: Color::BLACK.alpha(0.25),
            shadow_modal: Color::BLACK.alpha(0.40),
            shadow_dialog: Color::BLACK.alpha(0.65),
            shadow_menu: Color::BLACK.alpha(0.55),
            dialog_inset: Color::WHITE,
            control_highlight: Color::WHITE.alpha(0.16),
            native_checkbox: c("#0075ff"),
            project_colors: project_colors(false),
            dialog_footer: c("#fafafa"),
            warning_surface: c("#fcf4e8"),
            field: surfaces::field(false),
            glass: surfaces::glass(false),
            details: surfaces::details(false),
            diff_addition_fg: rune::oklch(0.508, 0.118, 165.612),
            diff_deletion_fg: rune::oklch(0.505, 0.213, 27.518),
            composer: surfaces::composer(false),
            model_picker: surfaces::model_picker(false),
            markdown: surfaces::markdown(false, false),
            message_markdown: surfaces::markdown(false, true),
        }
    }
}

#[cfg(test)]
mod tests;
