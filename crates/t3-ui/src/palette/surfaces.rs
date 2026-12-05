//! Translucent CSS colours flattened onto the one surface each sits on, grouped by the piece of
//! UI that paints them: form fields, the `dropdown-glass` overlays, the thread details card, the
//! composer, its model picker and chat Markdown. Each is the pixel Chromium paints for the upstream expression in its
//! doc comment (checked in `matches_chromium`), so it draws the same in Rune's linear blend.
//!
//! Tailwind's `x/N` is `color-mix(in oklab, x N%, transparent)`; the dark theme's `--muted`,
//! `--accent`, `--border` and `--input` are white at 3%, 4%, 8% and 11%, so `border/70` there is
//! white at 5.6% over the surface, not the opaque `border` (which is flattened onto the page).

use rune::Color;

use super::c;

/// The focus and invalid states of a text field's frame, on one fill.
#[derive(Clone, Copy, Debug)]
pub struct FieldRing {
    /// `ring-ring/24`: the 3 px inset focus ring.
    pub focus_ring: Color,
    /// `has-aria-invalid:border-destructive/36`.
    pub invalid_border: Color,
    /// `has-focus-visible:has-aria-invalid:border-destructive/64`.
    pub invalid_focus_border: Color,
    /// `ring-destructive/16` (`dark:ring-destructive/24`): the invalid field's focus ring.
    pub invalid_focus_ring: Color,
}

/// `Input`, `Textarea`, `InputGroup` and `SelectTrigger` (`components/ui/input.tsx` and
/// friends), whose fill is `bg-background` in light and `dark:bg-input/32` (the palette's
/// `input_32`).
#[derive(Clone, Copy, Debug)]
pub struct FieldColors {
    /// The rings over the field's own fill (`input_32`).
    pub on_fill: FieldRing,
    /// The rings over `bg-background`: a ghost `InputGroup` while focused
    /// (`has-[input:focus-visible]:bg-background`).
    pub on_bg: FieldRing,
    /// `border-input` over the field's fill: `--input` (zinc-300) in light, white at 11% over
    /// `input_32` in dark. The select trigger's border.
    pub border: Color,
    /// A textarea's placeholder: Tailwind preflight's `color-mix(in oklab, currentcolor 50%,
    /// transparent)` over the field (upstream's `Textarea` does not set `placeholder:`).
    pub placeholder: Color,
    /// A ghost `InputGroup` under the pointer: `hover:bg-muted/40` over the page.
    pub ghost_hover: Color,
}

/// What sits on the `dropdown-glass` fill (the palette's `dropdown_glass`): menus, select
/// popups, toasts, the popover find bar and the composer's model picker.
#[derive(Clone, Copy, Debug)]
pub struct GlassColors {
    /// `dropdown-glass`'s `border: 1px solid color-mix(in srgb, var(--contrast-foreground) 10%,
    /// transparent)`.
    pub border: Color,
    /// `data-highlighted:bg-accent`: zinc-100 in light, white at 4% in dark.
    pub highlight: Color,
    /// `data-checked:bg-foreground/[0.08]` (`data-selected:` in a select).
    pub checked: Color,
    /// A popover `InputGroup` while focused: `border-[color-mix(in_srgb,
    /// var(--contrast-foreground)_18%,transparent)]`.
    pub focus_border: Color,
    /// A toast's close orb: `bg-popover/92`.
    pub toast_close: Color,
    /// The orb's `border-border/60`, over [`Self::toast_close`].
    pub toast_close_border: Color,
}

/// The composer card (`ComposerSurface.tsx`) and its buttons.
#[derive(Clone, Copy, Debug)]
pub struct ComposerColors {
    /// `before:bg-(--chat-composer-glass-surface)/(--glass-opacity)`: `--card` (dark
    /// `--surface-raised`, the same colour) at 80% over the page.
    pub surface: Color,
    /// `--chat-composer-outline` over [`Self::surface`]: `rgb(0 0 0 / 8%)` in light,
    /// `color-mix(in srgb, white 5%, transparent)` in dark.
    pub outline: Color,
    /// Dark's `inset-shadow-2xs` in `--chat-composer-highlight` (`rgb(255 255 255 / 3%)`),
    /// flattened over the surface. Transparent in light, which has none.
    pub highlight: Color,
    /// `[:hover,[data-pressed]]:bg-accent` over the surface: a ghost footer button, the model
    /// trigger under the pointer or open.
    pub hover: Color,
    /// The model trigger's label at rest: `text-foreground/80` over the surface.
    pub trigger_ink: Color,
    /// The send button while disabled: `disabled:bg-foreground/12` over the surface.
    pub send_disabled: Color,
    /// `hover:bg-message-action-hover`: `color-mix(in srgb, var(--primary) 90%,
    /// var(--background))`.
    pub send_hover: Color,
    /// `inset-shadow-control-highlight` (`0 1px rgb(255 255 255 / 16%)`) over the send button's
    /// `bg-message-action`.
    pub send_highlight: Color,
    /// `enabled:shadow-message-action/24` on `shadow-xs`. A shadow, so it keeps its alpha.
    pub send_shadow: Color,
    /// `StopGenerationButton`: `bg-destructive/90` over the surface.
    pub stop: Color,
    /// `inset-shadow-control-highlight` over [`Self::stop`].
    pub stop_highlight: Color,
    /// `shadow-destructive/24` on `shadow-xs`. Keeps its alpha.
    pub stop_shadow: Color,
}

/// The composer's model picker (`ModelPickerContent.tsx`, `ModelPickerSidebar.tsx`,
/// `ModelListRow.tsx`), on its `PopoverPopup`'s `dropdown-glass`.
#[derive(Clone, Copy, Debug)]
pub struct ModelPickerColors {
    /// The provider rail: `bg-muted/30` over the glass.
    pub rail: Color,
    /// A rail item under the pointer: `hover:bg-foreground/10` over [`Self::rail`].
    pub rail_hover: Color,
    /// The rail's divider: `border-b border-border/70` over [`Self::rail`].
    pub rail_divider: Color,
    /// The model list column: `bg-muted/40` over the glass.
    pub list: Color,
    /// `border-border/70` over [`Self::list`]: the column's left edge, the search line and the
    /// provider notice's top.
    pub list_border: Color,
    /// A highlighted or hovered row: `bg-foreground/[0.09]` over [`Self::list`].
    pub row_hover: Color,
    /// The favourite star (`ghost-muted`) under the pointer: `bg-accent` over [`Self::list`].
    pub star_hover: Color,
    /// A row's sub-provider: `text-muted-foreground/70` over [`Self::list`].
    pub sub_provider: Color,
    /// The New badge: `bg-update/15` over [`Self::list`] (`--update` is `--primary`).
    pub new_fill: Color,
    /// The New badge's `border-update/35`, over [`Self::new_fill`].
    pub new_border: Color,
}

/// The thread details card (`ThreadDetailsCard.tsx`, `threadDetailsPanelStyles.ts`), on its
/// `dropdown-glass` fill (the palette's `dropdown_glass`). Its rim is [`GlassColors::border`].
#[derive(Clone, Copy, Debug)]
pub struct DetailsColors {
    /// The rows' label ink: `text-foreground/80` over the glass.
    pub row_ink: Color,
    /// A row, split half or select half under the pointer (or pressed, or its menu open):
    /// `hover:!bg-black/[0.035]` in light, `dark:hover:!bg-white/[0.08]`, over the glass.
    pub row_hover: Color,
    /// The rule between sections and the split hairline in use: `border-border/65` over the
    /// glass (`border` is `white/8%` in dark, so white at 5.2% there).
    pub divider: Color,
}

/// `.chat-markdown` on one surface: the page (an assistant message) or the user bubble
/// (`--message-surface`).
#[derive(Clone, Copy, Debug)]
pub struct MarkdownColors {
    /// `MarkdownCodeBlock`: `bg-secondary` in light, `dark:bg-input/32` over the surface.
    pub code_fill: Color,
    /// Its `border-border/70` over `bg-secondary` in light; `dark:border-transparent`.
    pub code_border: Color,
    /// `.chat-markdown-codeblock-header`: `color-mix(in srgb, var(--contrast-foreground) 72%,
    /// transparent)` over [`Self::code_fill`].
    pub code_header: Color,
    /// A code-block button with wrap on (`secondary`): `bg-secondary` over the code fill.
    pub code_button_active: Color,
    /// A code-block button under the pointer: `bg-accent` over the code fill.
    pub code_button_hover: Color,
    /// `.chat-markdown table` rules: `color-mix(in srgb, var(--contrast-border) 60%,
    /// transparent)`.
    pub table_rule: Color,
    /// `blockquote`'s `color-mix(in srgb, currentcolor 35%, transparent)`, where currentcolor is
    /// `text-foreground/90` on the page and the plain foreground in the bubble.
    pub quote_rule: Color,
    /// Inline code: `color-mix(in srgb, var(--contrast-foreground) 10%, transparent)` (the
    /// bubble's `--contrast-message-foreground` is the same foreground).
    pub inline_code: Color,
    /// The table's scrollbar thumb: `color-mix(in srgb, var(--muted-foreground) 60%,
    /// transparent)`, and 80% under the pointer.
    pub scroll_thumb: Color,
    pub scroll_thumb_hover: Color,
}

pub(super) fn field(dark: bool) -> FieldColors {
    if dark {
        FieldColors {
            on_fill: FieldRing {
                focus_ring: c("#122040"),
                invalid_border: c("#601c20"),
                invalid_focus_border: c("#a32d32"),
                invalid_focus_ring: c("#421618"),
            },
            on_bg: FieldRing {
                focus_ring: c("#0c1a3a"),
                invalid_border: c("#5b171b"),
                invalid_focus_border: c("#a02a2f"),
                invalid_focus_ring: c("#3c1012"),
            },
            border: c("#242424"),
            placeholder: c("#7f7f7f"),
            ghost_hover: c("#030303"),
        }
    } else {
        // Light's field fill is the page, so both rings are the same.
        let ring = FieldRing {
            focus_ring: c("#c5d2f3"),
            invalid_border: c("#fcb1b4"),
            invalid_focus_border: c("#fb777e"),
            invalid_focus_ring: c("#fbdadc"),
        };
        FieldColors {
            on_fill: ring,
            on_bg: ring,
            border: c("#d4d4d8"),
            placeholder: c("#8a8a8c"),
            ghost_hover: c("#fbfbfb"),
        }
    }
}

pub(super) fn glass(dark: bool) -> GlassColors {
    if dark {
        GlassColors {
            border: c("#252525"),
            highlight: c("#171717"),
            checked: c("#1f1f1f"),
            focus_border: c("#373737"),
            toast_close: c("#111111"),
            toast_close_border: c("#1c1c1c"),
        }
    } else {
        GlassColors {
            border: c("#e7e7e8"),
            highlight: c("#f4f4f5"),
            checked: c("#ededed"),
            focus_border: c("#d5d5d6"),
            toast_close: c("#ffffff"),
            toast_close_border: c("#efeff1"),
        }
    }
}

pub(super) fn composer(dark: bool) -> ComposerColors {
    if dark {
        ComposerColors {
            surface: c("#0e0e0e"),
            outline: c("#1a1a1a"),
            highlight: c("#151515"),
            hover: c("#171717"),
            trigger_ink: c("#c6c6c6"),
            send_disabled: c("#2a2a2a"),
            send_hover: c("#2f60d9"),
            send_highlight: c("#5482f3"),
            send_shadow: rune::oklch(0.571, 0.21, 264.0).alpha(0.24),
            stop: c("#e33c44"),
            stop_highlight: c("#e75b62"),
            stop_shadow: c("#fb414a").alpha(0.24),
        }
    } else {
        ComposerColors {
            surface: c("#fefefe"),
            outline: c("#eaeaea"),
            highlight: Color::TRANSPARENT,
            hover: c("#f4f4f5"),
            trigger_ink: c("#464649"),
            send_disabled: c("#e2e2e2"),
            send_hover: c("#3160db"),
            send_highlight: c("#3f6ade"),
            send_shadow: rune::oklch(0.488, 0.217, 264.0).alpha(0.24),
            stop: c("#fb414a"),
            stop_highlight: c("#fb5f67"),
            stop_shadow: rune::oklch(0.637, 0.237, 25.331).alpha(0.24),
        }
    }
}

pub(super) fn model_picker(dark: bool) -> ModelPickerColors {
    if dark {
        ModelPickerColors {
            rail: c("#101010"),
            rail_hover: c("#272727"),
            rail_divider: c("#1d1d1d"),
            list: c("#111111"),
            list_border: c("#1e1e1e"),
            row_hover: c("#252525"),
            star_hover: c("#1a1a1a"),
            sub_provider: c("#767676"),
            new_fill: c("#161e32"),
            new_border: c("#203874"),
        }
    } else {
        ModelPickerColors {
            rail: c("#fdfdfd"),
            rail_hover: c("#e5e5e6"),
            rail_divider: c("#ececee"),
            list: c("#fdfdfd"),
            list_border: c("#ececee"),
            row_hover: c("#e8e8e8"),
            star_hover: c("#f4f4f5"),
            sub_provider: c("#9b9ba2"),
            new_fill: c("#dbe3f7"),
            new_border: c("#97afec"),
        }
    }
}

pub(super) fn details(dark: bool) -> DetailsColors {
    if dark {
        DetailsColors {
            row_ink: c("#c6c6c6"),
            row_hover: c("#212121"),
            divider: c("#1b1b1b"),
        }
    } else {
        DetailsColors {
            row_ink: c("#464649"),
            row_hover: c("#f6f6f6"),
            divider: c("#ededef"),
        }
    }
}

/// `.chat-markdown` on the page (`user: false`) or in the user bubble (`user: true`).
pub(super) fn markdown(dark: bool, user: bool) -> MarkdownColors {
    match (dark, user) {
        (true, false) => MarkdownColors {
            code_fill: c("#090909"),
            code_border: Color::TRANSPARENT,
            code_header: c("#b3b3b3"),
            code_button_active: c("#101010"),
            code_button_hover: c("#121212"),
            table_rule: c("#0c0c0c"),
            quote_rule: c("#4d4d4d"),
            inline_code: c("#191919"),
            scroll_thumb: c("#616161"),
            scroll_thumb_hover: c("#818181"),
        },
        (true, true) => MarkdownColors {
            code_fill: c("#262626"),
            code_border: Color::TRANSPARENT,
            code_header: c("#bbbbbb"),
            code_button_active: c("#2c2c2c"),
            code_button_hover: c("#2e2e2e"),
            table_rule: c("#282828"),
            quote_rule: c("#696969"),
            inline_code: c("#333333"),
            scroll_thumb: c("#6d6d6d"),
            scroll_thumb_hover: c("#878787"),
        },
        (false, false) => MarkdownColors {
            code_fill: c("#fafafa"),
            code_border: c("#ebebed"),
            code_header: c("#575759"),
            code_button_active: c("#fafafa"),
            code_button_hover: c("#f4f4f5"),
            table_rule: c("#eeeef0"),
            quote_rule: c("#b5b5b5"),
            inline_code: c("#e4e4e5"),
            scroll_thumb: c("#a9a9af"),
            scroll_thumb_hover: c("#8d8d95"),
        },
        (false, true) => MarkdownColors {
            code_fill: c("#fafafa"),
            code_border: c("#ebebed"),
            code_header: c("#575759"),
            code_button_active: c("#fafafa"),
            code_button_hover: c("#f4f4f5"),
            table_rule: c("#e7e7ea"),
            quote_rule: c("#a1a1a3"),
            inline_code: c("#d5d5d7"),
            scroll_thumb: c("#a2a2a9"),
            scroll_thumb_hover: c("#898992"),
        },
    }
}
