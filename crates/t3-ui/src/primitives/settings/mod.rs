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

mod preview;
mod themes;

pub use preview::{WireframePanes, theme_preview_button, wireframe};
pub use themes::{Appearance, ThemePreviewColors, ThemeSwatch, built_in_themes, colors_of};

use rune::{El, Icon, ScrollSpec, TextStyle, col, el, icon, row, text};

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
            let mut stack = col()
                .key(key)
                .w_full()
                .radius(12.0)
                .fill(p.card_40)
                .border(1.0, p.border_60)
                .border_layout();
            for (index, child) in children.into_iter().enumerate() {
                if index > 0 {
                    // `*:not-first:border-t *:not-first:border-border/50`.
                    stack = stack.child(
                        el()
                            .key(format!("{key}/divider/{index}"))
                            .w_full()
                            .h(1.0)
                            .fill(p.card_40_divider),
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

/// Lucide `undo-2`, the reset affordance.
static UNDO_2: Icon = Icon {
    name: "settings-undo-2",
    view: 24.0,
    body: r#"<path d="M9 14 4 9l5-5" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5v0a5.5 5.5 0 0 1-5.5 5.5H11" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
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
