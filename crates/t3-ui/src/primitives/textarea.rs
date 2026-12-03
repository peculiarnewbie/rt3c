//! Ported from upstream `apps/web/src/components/ui/textarea.tsx` (T3 Code 23edd5bf83).
//!
//! The bordered box around the field is `relative inline-flex w-full rounded-lg border
//! border-input bg-background text-base text-foreground shadow-xs/5`, with a 1 px inset
//! highlight in the resting state. The field itself is `field-sizing-content max-h-64 w-full
//! px-[calc(--spacing(3)-1px)] py-[calc(--spacing(1.5)-1px)] outline-none wrap-anywhere sm:text-sm`,
//! at least `min-h-17.5` tall until its text grows it, then scrolling at `max-h-64`. Focus paints
//! `border-ring` under a 3 px inset `ring-ring/24`; invalid switches both to `--destructive`;
//! disabled drops the shadows and draws the whole box at 64%. Live focus paints the inset ring
//! and drops the shadows; Rune cannot recolour an ancestor's border on focus-within, so the
//! resting border stays.
//!
//! The web app is always above Tailwind's `sm:` breakpoint on desktop, so this uses `text-sm`
//! and the `sm:` metrics; the `max-sm:min-h-*` variants are not ported.

use crate::palette::over;
use crate::{Palette, type_scale};
use rune::{Color, El, Shadow, TextEdit, TextStyle, auto_grow, col, text_input};

/// `text-sm` with Tailwind's 20 px line height (Rune's default is 1.25em, 17.5 px).
const FIELD_TEXT: TextStyle = type_scale::SM.lh(20.0);

/// `max-h-64`: the field scrolls once its text is taller than this.
const MAX_H: f32 = 256.0;

/// The `size` prop of upstream's `Textarea`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextareaSize {
    Sm,
    #[default]
    Default,
    Lg,
}

struct Metrics {
    px: f32,
    py: f32,
    /// `min-h-16.5` / `min-h-17.5` / `min-h-18.5` including the field's own padding.
    min_h: f32,
}

impl TextareaSize {
    fn metrics(self) -> Metrics {
        // `px-[calc(--spacing(3)-1px)]` and `py-[calc(--spacing(1.5)-1px)]` at Tailwind's 4 px
        // spacing; the border around the field is what the `-1px` accounts for.
        match self {
            TextareaSize::Sm => Metrics { px: 9.0, py: 3.0, min_h: 66.0 },
            TextareaSize::Default => Metrics { px: 11.0, py: 5.0, min_h: 70.0 },
            TextareaSize::Lg => Metrics { px: 11.0, py: 7.0, min_h: 74.0 },
        }
    }
}

/// A multi-line text field, the Rune port of upstream's `Textarea`.
///
/// Build it from the app's [`TextEdit`] and route edits back with [`Textarea::on_edit`]:
///
/// ```ignore
/// Textarea::new(&s.draft)
///     .placeholder("Message")
///     .invalid(s.draft_invalid)
///     .on_edit(|s: &mut App| &mut s.draft)
///     .build(p)
/// ```
pub struct Textarea<'a> {
    edit: &'a TextEdit,
    size: TextareaSize,
    rows: Option<usize>,
    placeholder: String,
    label: Option<String>,
    invalid: bool,
    disabled: bool,
    focused: bool,
    field_hooks: Vec<Box<dyn FnOnce(El) -> El>>,
}

impl<'a> Textarea<'a> {
    /// A default-size field showing `edit`; route edits back with [`Textarea::on_edit`].
    pub fn new(edit: &'a TextEdit) -> Self {
        Self {
            edit,
            size: TextareaSize::Default,
            rows: None,
            placeholder: String::new(),
            label: None,
            invalid: false,
            disabled: false,
            focused: false,
            field_hooks: Vec::new(),
        }
    }

    /// Upstream's `size` prop.
    pub fn size(mut self, size: TextareaSize) -> Self {
        self.size = size;
        self
    }

    /// Upstream's `rows` prop: at least that many lines tall; the text still grows it up to
    /// `max-h-64`.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = Some(rows);
        self
    }

    /// Upstream's `placeholder` prop, drawn in `currentColor` at 50% like Tailwind's
    /// `::placeholder`.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The field's accessible name, as upstream's `aria-label`. Rune warns in debug builds when a
    /// focusable text field has none, so real callers always set one.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Upstream's `aria-invalid`: a `--destructive` border, and a destructive focus ring.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Upstream's `disabled` prop: the whole box at `opacity-64`, no shadows, and no editing.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draws the focus border and ring as if the field had focus, for gallery snapshots. Live
    /// focus draws the inset ring itself (`:focus-within`), so real fields leave this `false`.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Adds a builder step to the inner text field, for anything this primitive does not wrap
    /// (`on_input_selection`, `on_submit`, `max_len`, ...).
    pub fn on_field(mut self, f: impl FnOnce(El) -> El + 'static) -> Self {
        self.field_hooks.push(Box::new(f));
        self
    }

    /// Route the field's edits back to the app's [`TextEdit`], and make plain Return break the
    /// line as a `<textarea>` does instead of pressing the window's default button.
    pub fn on_edit<S: 'static>(
        mut self,
        f: impl for<'e> Fn(&'e mut S) -> &'e mut TextEdit + 'static,
    ) -> Self {
        let f = std::rc::Rc::new(f);
        self.field_hooks.push(Box::new(move |field| {
            let edit = std::rc::Rc::clone(&f);
            let submit = std::rc::Rc::clone(&f);
            field
                .on_edit(move |s: &mut S| edit(s))
                .on_submit(move |s: &mut S, _tx: &mut rune::Tx| {
                    submit(s).insert("\n");
                })
        }));
        self
    }

    /// The field inside its bordered box.
    pub fn build(self, p: &Palette) -> El {
        // Upstream is `bg-background` in light and `dark:bg-input/32`; the palette has no theme
        // flag, so read dark from its true-black canvas. `over` flattens the CSS `x / 32%`
        // fill the way the palette flattens every other alpha colour.
        // TODO(t3-ui): a theme flag on Palette.
        let dark = p.bg == Color::BLACK;
        let fill = if dark { over(p.bg, p.input, 0.32) } else { p.bg };

        let rest_border = if self.invalid {
            over(fill, p.destructive, 0.36)
        } else {
            p.input
        };
        let focus_border = if self.invalid {
            over(fill, p.destructive, 0.64)
        } else {
            p.primary
        };
        // `ring-ring/24`, or `ring-destructive/16` (`/24` in dark) when invalid. `--ring` is
        // `--primary` upstream and the palette has no ring token.
        // TODO(t3-ui): a `ring` palette token.
        let ring = if self.invalid {
            over(fill, p.destructive, if dark { 0.24 } else { 0.16 })
        } else {
            over(fill, p.primary, 0.24)
        };
        let show_focus = self.focused && !self.disabled;
        let border = if show_focus { focus_border } else { rest_border };

        // Tailwind's preflight draws a textarea's placeholder in `currentColor` at 50%, and
        // upstream's `Textarea` does not override it with `placeholder:text-placeholder` the way
        // `Input` does. Flattened over the field so it paints the same in Rune's linear blend.
        let placeholder_ink = over(fill, p.fg, 0.5);

        let m = self.size.metrics();
        let min_h = match self.rows {
            Some(rows) => rows.max(1) as f32 * FIELD_TEXT.line_px() + 2.0 * m.py,
            None => m.min_h,
        };

        let mut field = text_input(self.edit, FIELD_TEXT)
            .key("input")
            .w_full()
            .wrap_anywhere()
            .px(m.px)
            .py(m.py)
            .color(p.fg)
            .caret_color(p.fg)
            .disabled(self.disabled)
            .reveal_caret_on_focus(true);
        if let Some(label) = &self.label {
            field = field.label(label.clone());
        }
        if !self.placeholder.is_empty() {
            field = field.placeholder(self.placeholder.clone(), placeholder_ink);
        }
        for hook in self.field_hooks {
            field = hook(field);
        }

        // `field-sizing: content` in a box capped at `max-h-64`: start at the size's minimum
        // height, grow with each wrapped line, then scroll inside.
        let viewport = auto_grow(field, 1, 1).min_h(min_h).max_h(MAX_H);

        let mut shell = col()
            .w_full()
            .radius(8.0)
            .fill(fill)
            .border(1.0, border)
            .border_layout()
            .child(viewport);

        if !show_focus && !self.invalid && !self.disabled {
            // `shadow-xs/5` outside, and the before-layer's `0 1px black/4%`
            // (`0 -1px white/6%` in dark) inside the border.
            shell = shell
                .shadow(1.0, 2.0, over(p.bg, Color::BLACK, 0.05))
                .box_shadow(Shadow {
                    y: if dark { -1.0 } else { 1.0 },
                    color: over(
                        fill,
                        if dark { Color::WHITE } else { Color::BLACK },
                        if dark { 0.06 } else { 0.04 },
                    ),
                    inset: true,
                    ..Shadow::default()
                });
        }

        if show_focus {
            // `ring-inset` 3 px: inside the 1 px border, over the fill.
            shell = shell.outline(3.0, -4.0, ring);
        } else if !self.disabled {
            // `has-focus-visible:border-ring`, approximated live; the border colour cannot follow
            // focus-within in Rune, so only the inset ring and `shadow-none` change on focus.
            shell = shell
                .focus_within_ring(3.0, -4.0, ring)
                .focus_within_flat();
        }

        if self.disabled {
            shell = shell.opacity(0.64);
        }
        shell
    }
}

/// Every size, state and growth example side by side, for the `ui-gallery` scene.
pub fn story(p: &Palette) -> El {
    let empty = TextEdit::new("");
    let small = Textarea::new(&empty)
        .label("Small textarea")
        .size(TextareaSize::Sm)
        .placeholder("Small")
        .build(p);
    let default = Textarea::new(&empty)
        .label("Default textarea")
        .placeholder("Default")
        .build(p);
    let large = Textarea::new(&empty)
        .label("Large textarea")
        .size(TextareaSize::Lg)
        .placeholder("Large")
        .build(p);
    let rows = Textarea::new(&empty)
        .label("Four-row textarea")
        .rows(4)
        .placeholder("Rows = 4")
        .build(p);

    let focused_edit = TextEdit::new("Focused");
    let invalid_edit = TextEdit::new("Invalid");
    let disabled_edit = TextEdit::new("Disabled");
    let two_lines = TextEdit::new("Looks good to me.\nShip it.");
    let five_lines = TextEdit::new(
        "The text grows the field line by line.\nUp to the maximum height it keeps \
         scrolling inside, with the caret kept in view.\nAn explicit line break starts \
         the next line.\nWrapped text counts too.",
    );
    let overflow = TextEdit::new(
        "One\nTwo\nThree\nFour\nFive\nSix\nSeven\nEight\nNine\nTen\nEleven\nTwelve\nThirteen\n\
         Fourteen\nFifteen\nSixteen\nSeventeen\nEighteen\nNineteen\nTwenty",
    );

    let sample = |key: &'static str, width: f32, field: El| {
        col().key(key).w(width).child(field)
    };

    col()
        .key("story")
        .gap(12.0)
        .child(
            rune::row()
                .key("sizes")
                .items_start()
                .gap(8.0)
                .child(sample("sm", 156.0, small))
                .child(sample("default", 156.0, default))
                .child(sample("large", 156.0, large))
                .child(sample("rows", 156.0, rows)),
        )
        .child(
            rune::row()
                .key("states")
                .items_start()
                .gap(12.0)
                .child(sample(
                    "variants",
                    209.0,
                    col()
                        .gap(8.0)
                        .child(
                            Textarea::new(&focused_edit)
                                .label("Focused textarea")
                                .focused(true)
                                .build(p),
                        )
                        .child(
                            Textarea::new(&invalid_edit)
                                .label("Invalid textarea")
                                .invalid(true)
                                .build(p),
                        )
                        .child(
                            Textarea::new(&disabled_edit)
                                .label("Disabled textarea")
                                .disabled(true)
                                .build(p),
                        ),
                ))
                .child(sample(
                    "grows",
                    209.0,
                    col()
                        .gap(8.0)
                        .child(Textarea::new(&two_lines).label("Two lines").build(p))
                        .child(Textarea::new(&five_lines).label("Growing text").build(p)),
                ))
                .child(sample(
                    "scrolls",
                    209.0,
                    Textarea::new(&overflow).label("Scrolls at max height").build(p),
                )),
        )
}

