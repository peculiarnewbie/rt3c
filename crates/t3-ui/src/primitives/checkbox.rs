//! Ported from upstream `apps/web/src/components/ui/checkbox.tsx` (T3 Code 23edd5bf83).
//!
//! The web checkbox is Base UI's checkbox with a hand-drawn mark. On a desktop-width window
//! (`sm:`) the box is 16 pt square with a 1 px `--input` border and a 4 pt radius; its mark is a
//! 12 pt SVG stroke. Checked boxes fill with `--primary` and draw the mark in
//! `--primary-foreground`; indeterminate boxes keep the plain surface and draw a dash in
//! `--foreground`. `CheckboxMark` is the same look without the hidden input, for a row that is
//! itself the button.

use crate::Palette;
use rune::{Color, El, Icon, Shadow, el, icon, row};

/// The check glyph: upstream's 24 pt path, drawn by a 12 pt icon (`size-3` at `sm`).
static CHECK: Icon = Icon {
    name: "checkbox-check",
    view: 24.0,
    body: r#"<path d="M5.252 12.7 10.2 18.63 18.748 5.37" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The indeterminate glyph: upstream's horizontal path, with the same 3 pt round stroke.
static DASH: Icon = Icon {
    name: "checkbox-dash",
    view: 24.0,
    body: r#"<path d="M5.252 12h13.496" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round"/>"#,
};

/// Base UI's checkbox state (`data-checked`, `data-unchecked`, `data-indeterminate`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckboxState {
    Unchecked,
    Checked,
    Indeterminate,
}

/// Upstream's `variantClassNames`: `default` uses the standard `--input` border; `contrast`
/// strengthens it to `--foreground/55` for rows that carry their own selection tint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckboxVariant {
    #[default]
    Default,
    Contrast,
}

/// The non-state flags upstream's root reads from Base UI: `data-disabled` and `aria-invalid`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckboxOptions {
    pub variant: CheckboxVariant,
    pub disabled: bool,
    pub invalid: bool,
}

/// Whether the palette is the dark theme (the palette carries no theme flag; its canvas is
/// black in dark and near-white in light).
fn is_dark(p: &Palette) -> bool {
    p.bg.r < 0.5
}

/// An interactive checkbox: `role="checkbox"`, focusable, with its checked state published to
/// assistive technology. Give it a `.label(..)` and an `.on_press(..)` at the call site.
pub fn checkbox(p: &Palette, state: CheckboxState) -> El {
    checkbox_with(p, state, CheckboxOptions::default())
}

/// [`checkbox`] with upstream's `variant`, `disabled` and `aria-invalid` states.
pub fn checkbox_with(p: &Palette, state: CheckboxState, options: CheckboxOptions) -> El {
    let dark = is_dark(p);
    let ring = if options.invalid {
        // `focus-visible:aria-invalid:outline-destructive/48`, tinted lighter in dark.
        p.destructive.alpha(if dark { 0.24 } else { 0.48 })
    } else {
        // `--ring`, which this theme sets to `--primary`.
        p.primary
    };
    let mut control = visual(p, state, options);
    control = control.role("checkbox");
    if options.invalid {
        // `aria-invalid`, as upstream forwards the attribute to Base UI's root.
        control = control.invalid(true);
    }
    control = match state {
        CheckboxState::Unchecked => control.checked(false),
        CheckboxState::Checked => control.checked(true),
        CheckboxState::Indeterminate => control.checked_mixed(),
    };
    if options.disabled {
        // `data-disabled:opacity-64`; `El::disabled` also makes it read as dimmed and unhittable.
        control.disabled(true).opacity(0.64)
    } else {
        // The web's `focus-visible:outline-2 outline-offset-[-2px] outline-ring`. Rune's ring is
        // already keyboard-only. It sits outside the box rather than 2 px inside it: a checked
        // box fills its whole border box, and a ring drawn under that fill would be invisible.
        control.focusable(true).focus_ring(2.0, 2.0, ring)
    }
}

/// The checkbox's look without its interaction: for a row that is itself the button
/// (`CheckboxMark` upstream). `checked` draws the filled primary box and its white mark.
pub fn checkbox_mark(p: &Palette, checked: bool, variant: CheckboxVariant) -> El {
    let options = CheckboxOptions {
        variant,
        ..CheckboxOptions::default()
    };
    let state = if checked {
        CheckboxState::Checked
    } else {
        CheckboxState::Unchecked
    };
    visual(p, state, options).a11y_hidden()
}

/// Upstream's root plus indicator, flattened: the checked fill covers the whole 16 pt box,
/// including the border the indicator's `-inset-px` covers on the web.
fn visual(p: &Palette, state: CheckboxState, options: CheckboxOptions) -> El {
    let dark = is_dark(p);
    let checked = state == CheckboxState::Checked;
    let border = if checked {
        // The indicator covers the root's border when checked; painting the border the same
        // primary keeps the same outer edge.
        p.primary
    } else if options.invalid {
        // `aria-invalid:border-destructive/36`.
        p.destructive.alpha(0.36)
    } else {
        match options.variant {
            CheckboxVariant::Default => p.input,
            // `variantClassNames.contrast`: `border-foreground/55`.
            CheckboxVariant::Contrast => p.fg.alpha(0.55),
        }
    };
    // Unchecked dark is `bg-input/32`, a faint white tint. The palette has no flattened token
    // for it, so the closest surface is used.
    // TODO(t3-ui): a dark unchecked checkbox fill (`--input` at 32%).
    let fill = if checked { p.primary } else { p.bg };
    let mut control = el()
        .size(16.0, 16.0)
        .center()
        .radius(4.0)
        .fill(fill)
        .border(1.0, border)
        .border_layout();
    // The web root's `::before` draws a 1 px shadow inside the box while it is unchecked,
    // enabled and valid: black/4% along the bottom in light, white/6% along the top in dark.
    if state == CheckboxState::Unchecked && !options.disabled && !options.invalid {
        control = control.box_shadow(Shadow {
            y: if dark { 1.0 } else { -1.0 },
            color: if dark {
                Color::WHITE.alpha(0.06)
            } else {
                Color::BLACK.alpha(0.04)
            },
            inset: true,
            ..Shadow::default()
        });
    }
    match state {
        CheckboxState::Unchecked => control,
        CheckboxState::Checked => control.child(icon(&CHECK, 12.0).color(p.primary_fg)),
        CheckboxState::Indeterminate => control.child(icon(&DASH, 12.0).color(p.fg)),
    }
}

/// Every state and variant side by side, plus the disabled and invalid edges.
pub fn story(p: &Palette) -> El {
    use rune::col;

    let states = |variant, disabled| {
        [
            ("Unchecked", CheckboxState::Unchecked),
            ("Checked", CheckboxState::Checked),
            ("Indeterminate", CheckboxState::Indeterminate),
        ]
        .into_iter()
        .fold(row().gap(12.0).center_y(), |r, (label, state)| {
            r.child(
                checkbox_with(
                    p,
                    state,
                    CheckboxOptions {
                        variant,
                        disabled,
                        ..CheckboxOptions::default()
                    },
                )
                .label(label),
            )
        })
    };
    col()
        .gap(12.0)
        .child(states(CheckboxVariant::Default, false))
        .child(states(CheckboxVariant::Contrast, false))
        .child(states(CheckboxVariant::Default, true))
        .child(
            row().gap(12.0).center_y().child(
                checkbox_with(
                    p,
                    CheckboxState::Unchecked,
                    CheckboxOptions {
                        invalid: true,
                        ..CheckboxOptions::default()
                    },
                )
                .label("Invalid"),
            ),
        )
}
