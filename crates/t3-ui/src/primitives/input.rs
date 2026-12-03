//! Text fields and input groups, from upstream `apps/web/src/components/ui/input.tsx` and
//! `apps/web/src/components/ui/input-group.tsx` at 23edd5bf83.
//!
//! Upstream builds a field from an outer span that owns the border, fill and focus halo, and an
//! unstyled `<input>` inside it. [`Input`] does the same around Rune's [`text_input`], and
//! [`InputGroup`] composes that same field with leading/trailing addons in a shared frame.
//!
//! The desktop web app sits above Tailwind's `sm:` breakpoint, so this uses the `sm:` metrics:
//! default 30 px line box in a 32 px frame (14 px text), compact 28 px in 30 (12 px), sm 26 px in
//! 28, lg 34 px in 36. Shapes: `rounded-lg` (8 px) except compact's `rounded-md` (6 px).

use crate::palette::over;
use crate::primitives::kbd::{KbdVariant, kbd};
use crate::{Palette, type_scale};
use rune::{
    Color, Cursor, El, Icon, Shadow, TextEdit, TextStyle, Tx, col, icon, row, text, text_input,
};

/// `Input`'s `size` prop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputSize {
    #[default]
    Default,
    Compact,
    Sm,
    Lg,
}

/// `Input`'s `font` prop: `font-mono tabular-nums`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputFont {
    #[default]
    Default,
    Mono,
}

/// `InputGroup`'s `variant` prop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputGroupVariant {
    #[default]
    Default,
    /// The find bars: `dropdown-glass`, `rounded-2xl`, no focus ring.
    Popover,
    /// Borderless until hovered or focused (file browser and preview address bars).
    Ghost,
}

/// `InputGroup`'s `size` prop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputGroupSize {
    #[default]
    Default,
    Lg,
}

/// `InputGroupAddon`'s `align` prop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddonAlign {
    InlineStart,
    InlineEnd,
    BlockStart,
    BlockEnd,
}

/// Metrics of one `size`, from upstream's `sm:` classes (the desktop app always meets `sm:`).
#[derive(Clone, Copy)]
struct Metrics {
    /// The frame's border-box height: the input's line box plus its 1 px border.
    frame: f32,
    /// The input's line box, which is also its CSS line-height.
    line: f32,
    /// The input's horizontal padding. At its default size this is
    /// `calc(--spacing(3) - 1px)` = 11 px, leaving 12 px from the frame's edge.
    pad: f32,
    font: TextStyle,
    radius: f32,
}

fn metrics(size: InputSize, font: InputFont) -> Metrics {
    let (frame, line, pad, mut style, radius) = match size {
        InputSize::Default => (32.0, 30.0, 11.0, type_scale::SM, 8.0),
        InputSize::Compact => (30.0, 28.0, 9.0, type_scale::XS, 6.0),
        InputSize::Sm => (28.0, 26.0, 9.0, type_scale::SM, 8.0),
        InputSize::Lg => (36.0, 34.0, 11.0, type_scale::SM, 8.0),
    };
    if font == InputFont::Mono {
        // `font-mono tabular-nums`; the style's line box stays the size's own.
        style = style.mono().features("'tnum' 1");
    }
    style = style.lh(line);
    Metrics {
        frame,
        line,
        pad,
        font: style,
        radius,
    }
}

/// The field's fill. Light is `bg-background`; dark is `dark:bg-input/32`. `--input` in the
/// palette is already flattened opaque, so its 32% tint can't be recovered by mixing it.
// TODO(t3-ui): a flattened `input/32` token for dark field fills (closest today: `muted`).
fn field_fill(p: &Palette) -> Color {
    if dark(p) { p.muted } else { p.bg }
}

fn dark(p: &Palette) -> bool {
    p.bg == Color::BLACK
}

/// `--ring` is `--primary` in every theme upstream. The palette has no separate ring token.
// TODO(t3-ui): a `ring` token (it equals `primary` today).
fn ring(p: &Palette) -> Color {
    p.primary
}

/// The 1 px inner highlight upstream draws with a `::before` (`0 1px black/4%` in light,
/// `0 -1px white/6%` in dark).
fn inner_highlight(p: &Palette, fill: Color) -> Shadow {
    let dark = dark(p);
    Shadow {
        x: 0.0,
        y: if dark { -1.0 } else { 1.0 },
        blur: 0.0,
        spread: 0.0,
        color: over(
            fill,
            if dark { Color::WHITE } else { Color::BLACK },
            if dark { 0.06 } else { 0.04 },
        ),
        inset: true,
    }
}

/// `shadow-xs/5`: `0 1px 2px 0 rgb(0 0 0 / 5%)`.
fn drop_shadow() -> Shadow {
    Shadow {
        x: 0.0,
        y: 1.0,
        blur: 2.0,
        spread: 0.0,
        color: Color::BLACK.alpha(0.05),
        inset: false,
    }
}

fn invalid_ring_alpha(p: &Palette) -> f32 {
    if dark(p) { 0.24 } else { 0.16 }
}

fn focus_border(p: &Palette, fill: Color, invalid: bool) -> Color {
    if invalid {
        over(fill, p.destructive, 0.64)
    } else {
        ring(p)
    }
}

fn focus_ring(p: &Palette, fill: Color, invalid: bool) -> Color {
    if invalid {
        over(fill, p.destructive, invalid_ring_alpha(p))
    } else {
        over(fill, ring(p), 0.24)
    }
}

fn rest_border(p: &Palette, fill: Color, invalid: bool) -> Color {
    if invalid {
        over(fill, p.destructive, 0.36)
    } else {
        p.input
    }
}

/// A text field like upstream's `Input`.
///
/// ```ignore
/// input(&p, &s.draft)
///     .placeholder("Type a message…")
///     .on_edit(|s: &mut AppState| &mut s.slots.composer.draft)
///     .build()
/// ```
pub struct Input {
    palette: Palette,
    edit: TextEdit,
    placeholder: String,
    label: Option<String>,
    size: InputSize,
    font: InputFont,
    unstyled: bool,
    disabled: bool,
    invalid: bool,
    pad_start: Option<f32>,
    pad_end: Option<f32>,
    handlers: Vec<Box<dyn FnOnce(El) -> El>>,
}

impl Input {
    fn new(p: &Palette, edit: &TextEdit) -> Self {
        Self {
            palette: *p,
            edit: edit.clone(),
            placeholder: String::new(),
            label: None,
            size: InputSize::Default,
            font: InputFont::Default,
            unstyled: false,
            disabled: false,
            invalid: false,
            pad_start: None,
            pad_end: None,
            handlers: Vec::new(),
        }
    }

    /// The hint drawn while the field is empty, in `--placeholder` (`--muted-foreground`).
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The accessible name, for a field whose placeholder is not a name. Upstream callers set
    /// `aria-label` separately; without this the placeholder names the field.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn size(mut self, size: InputSize) -> Self {
        self.size = size;
        self
    }

    pub fn font(mut self, font: InputFont) -> Self {
        self.font = font;
        self
    }

    /// No frame: just the editor, for [`InputGroup`] or a caller that draws its own box.
    pub fn unstyled(mut self) -> Self {
        self.unstyled = true;
        self
    }

    /// `has-disabled:opacity-64`; the editor also refuses focus and edits.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// `aria-invalid`, with upstream's destructive border and focus halo.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Bind the field to a [`TextEdit`] in app state.
    pub fn on_edit<S: 'static>(
        mut self,
        f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    ) -> Self {
        self.handlers.push(Box::new(move |e| e.on_edit(f)));
        self
    }

    /// Return in a focused single-line field: submit.
    pub fn on_submit<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.handlers.push(Box::new(move |e| e.on_submit(f)));
        self
    }

    /// Called after the focused field's text changes.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.handlers.push(Box::new(move |e| e.on_input_change(f)));
        self
    }

    /// A focused field's key, before the editor. Return `true` to consume it.
    pub fn on_key<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &rune::KeyEvent, &mut Tx) -> bool + 'static,
    ) -> Self {
        self.handlers.push(Box::new(move |e| e.on_input_key(f)));
        self
    }

    /// Take focus when the field appears, as HTML's `autofocus`.
    pub fn autofocus(mut self) -> Self {
        self.handlers.push(Box::new(El::autofocus));
        self
    }

    /// The bare editor, without the frame.
    fn editor(&mut self, pad_start: f32, pad_end: f32) -> El {
        let p = self.palette;
        let m = metrics(self.size, self.font);
        let name = self
            .label
            .clone()
            .or_else(|| Some(self.placeholder.clone()).filter(|s| !s.is_empty()));

        let mut field = text_input(&self.edit, m.font)
            .single_line()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .h(m.line)
            .pl(pad_start)
            .pr(pad_end)
            .color(p.fg)
            .caret_color(p.fg)
            .placeholder(self.placeholder.clone(), p.muted_fg)
            .disabled(self.disabled)
            .invalid(self.invalid)
            // An `<input>` is always a Tab stop; the frame owns the focus halo.
            .focusable(true)
            .no_focus_ring();
        if let Some(name) = name {
            field = field.label(name);
        }
        if !self.disabled {
            for handler in self.handlers.drain(..) {
                field = handler(field);
            }
        }
        field
    }

    /// Build the field with its frame (or just the editor when [`Self::unstyled`]).
    pub fn build(mut self) -> El {
        let p = self.palette;
        let m = metrics(self.size, self.font);
        let fill = field_fill(&p);
        let border = rest_border(&p, fill, self.invalid);
        let field = self.editor(
            self.pad_start.unwrap_or(m.pad),
            self.pad_end.unwrap_or(m.pad),
        );

        if self.unstyled {
            // `w-full` without the frame; in a group the editor grows beside its addons.
            return field.grow(0.0).w_full();
        }

        let mut frame = row()
            .w_full()
            .min_w(0.0)
            .h(m.frame)
            .center_y()
            .radius(m.radius)
            .fill(fill)
            .border(1.0, border)
            .border_layout()
            .focus_within_ring(2.0, -3.0, focus_ring(&p, fill, self.invalid))
            .focus_border(focus_border(&p, fill, self.invalid))
            .focus_within_flat()
            .child(field);

        if !self.disabled {
            frame = frame
                .box_shadow(drop_shadow())
                .box_shadow(inner_highlight(&p, fill));
        } else {
            frame = frame.layer_opacity(0.64);
        }
        frame
    }
}

/// A field like upstream's `Input`.
pub fn input(p: &Palette, edit: &TextEdit) -> Input {
    Input::new(p, edit)
}

/// `InputGroup` plus the field it holds.
///
/// ```ignore
/// input_group(&p, &s.slots.find.query)
///     .addon(AddonAlign::InlineStart, icon(&SEARCH, 16.0).color(p.muted_fg))
///     .addon(AddonAlign::InlineEnd, kbd(&p, "⌘K", KbdVariant::Outline))
///     .on_edit(|s: &mut AppState| &mut s.slots.find.query)
///     .build()
/// ```
pub struct InputGroup {
    input: Input,
    variant: InputGroupVariant,
    size: InputGroupSize,
    addons: Vec<(AddonAlign, El)>,
}

impl InputGroup {
    fn new(p: &Palette, edit: &TextEdit) -> Self {
        Self {
            input: Input::new(p, edit).unstyled(),
            variant: InputGroupVariant::Default,
            size: InputGroupSize::Default,
            addons: Vec::new(),
        }
    }

    pub fn variant(mut self, variant: InputGroupVariant) -> Self {
        self.variant = variant;
        self
    }

    /// `default` or the find bar's `lg` (36 px frame).
    pub fn size(mut self, size: InputGroupSize) -> Self {
        self.size = size;
        self
    }

    /// The field's own size inside the group (upstream's `<InputGroupInput size="sm">`).
    pub fn input_size(mut self, size: InputSize) -> Self {
        self.input = self.input.size(size);
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.input = self.input.placeholder(placeholder);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.input = self.input.label(label);
        self
    }

    pub fn font(mut self, font: InputFont) -> Self {
        self.input = self.input.font(font);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.input = self.input.disabled(disabled);
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.input = self.input.invalid(invalid);
        self
    }

    /// One addon. Inline addons sit before/after the editor in reading order; block addons make
    /// the group a column, `block-start` above the editor and `block-end` below it.
    pub fn addon(mut self, align: AddonAlign, child: El) -> Self {
        self.addons.push((align, child));
        self
    }

    pub fn on_edit<S: 'static>(
        mut self,
        f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    ) -> Self {
        self.input = self.input.on_edit(f);
        self
    }

    pub fn on_submit<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.input = self.input.on_submit(f);
        self
    }

    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.input = self.input.on_change(f);
        self
    }

    pub fn on_key<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &rune::KeyEvent, &mut Tx) -> bool + 'static,
    ) -> Self {
        self.input = self.input.on_key(f);
        self
    }

    pub fn autofocus(mut self) -> Self {
        self.input = self.input.autofocus();
        self
    }

    pub fn build(mut self) -> El {
        let p = self.input.palette;
        let fill = field_fill(&p);
        let block = self
            .addons
            .iter()
            .any(|(a, _)| matches!(a, AddonAlign::BlockStart | AddonAlign::BlockEnd));
        let has_start = self
            .addons
            .iter()
            .any(|(a, _)| *a == AddonAlign::InlineStart);
        let has_end = self.addons.iter().any(|(a, _)| *a == AddonAlign::InlineEnd);

        // `has-data-[align=inline-start]:**:[[data-size=sm]_input]:ps-2`: with an addon on a
        // side, the editor keeps only its own 8 px there (`ps-2`), so the addon's 11 px padding
        // and the editor's text line up inside the frame.
        let m = metrics(self.input.size, self.input.font);
        let (pad_start, pad_end) = match self.variant {
            InputGroupVariant::Popover if !has_start => (15.0, if has_end { 8.0 } else { m.pad }),
            _ => (
                if has_start { 8.0 } else { m.pad },
                if has_end { 8.0 } else { m.pad },
            ),
        };
        let invalid = self.input.invalid;
        let disabled = self.input.disabled;
        let mut field = self.input.editor(pad_start, pad_end);
        if block {
            field = field.grow(0.0).w_full();
        }

        let radius = match self.variant {
            InputGroupVariant::Popover => 16.0,
            _ => 8.0,
        };
        let (border, frame_fill) = match self.variant {
            InputGroupVariant::Default => (p.input, fill),
            // `dropdown-glass`: a blurred popover fill with foreground at 10% as its border.
            // TODO(t3-ui): a `dropdown-glass` fill token (`popover` is the closest opaque token).
            InputGroupVariant::Popover => (over(p.popover, p.fg, 0.10), p.popover),
            InputGroupVariant::Ghost => (Color::TRANSPARENT, Color::TRANSPARENT),
        };

        // `rounded-[var(--control-radius)]`; the popover's find bar is `rounded-2xl`.
        let mut frame = if block {
            col().w_full().min_w(0.0)
        } else {
            row().w_full().min_w(0.0).center_y()
        };
        frame = frame
            .role("group")
            .radius(radius)
            .fill(frame_fill)
            .border(1.0, border)
            .border_layout();

        match self.variant {
            InputGroupVariant::Default => {
                frame = frame
                    .focus_within_ring(2.0, -3.0, focus_ring(&p, fill, invalid))
                    .focus_border(focus_border(&p, fill, invalid))
                    .focus_within_flat();
                if !disabled {
                    frame = frame
                        .box_shadow(drop_shadow())
                        .box_shadow(inner_highlight(&p, fill));
                }
            }
            InputGroupVariant::Popover => {
                // `has-[input:focus-visible]:ring-0`: only the border changes, to 18% foreground.
                frame = frame
                    .focus_border(over(p.popover, p.fg, 0.18))
                    .focus_within_flat();
            }
            InputGroupVariant::Ghost => {
                frame = frame
                    .focus_fill(p.bg)
                    .focus_within_ring(2.0, -3.0, focus_ring(&p, p.bg, invalid))
                    .focus_border(focus_border(&p, p.bg, invalid))
                    .hover_fill(over(p.bg, p.muted, 0.40));
            }
        }

        let mut starts = Vec::new();
        let mut ends = Vec::new();
        for (align, child) in self.addons {
            match align {
                AddonAlign::InlineStart | AddonAlign::BlockStart => starts.push((align, child)),
                AddonAlign::InlineEnd | AddonAlign::BlockEnd => ends.push((align, child)),
            }
        }
        for (align, child) in starts {
            frame = frame.child(addon(align, child));
        }
        frame = frame.child(field);
        for (align, child) in ends {
            frame = frame.child(addon(align, child));
        }

        if self.size == InputGroupSize::Lg && !block {
            frame = frame.h(36.0);
        }
        if disabled {
            frame = frame.layer_opacity(0.64);
        }
        frame
    }
}

/// `InputGroupAddon`: `flex h-auto cursor-text select-none items-center justify-center gap-2
/// leading-none`, with 11 px padding on the side that meets the frame (`px-3 - 1px`).
fn addon(align: AddonAlign, child: El) -> El {
    let mut addon = row().gap(8.0).center_y().cursor(Cursor::Text).child(child);
    match align {
        AddonAlign::InlineStart => addon = addon.pl(11.0).pr(0.0),
        AddonAlign::InlineEnd => addon = addon.pr(11.0).pl(0.0),
        AddonAlign::BlockStart => addon = addon.w_full().justify_start().px(11.0).pt(11.0),
        AddonAlign::BlockEnd => addon = addon.w_full().justify_start().px(11.0).pb(11.0),
    }
    addon
}

/// A text field with a shared frame for addons, like upstream's `InputGroup`.
pub fn input_group(p: &Palette, edit: &TextEdit) -> InputGroup {
    InputGroup::new(p, edit)
}

/// The search glyph the addon stories and feature code may reuse (Lucide `search`).
pub static SEARCH_ICON: Icon = Icon {
    name: "search",
    view: 24.0,
    body: r#"<circle cx="11" cy="11" r="8" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="m21 21-4.3-4.3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

fn cell(p: &Palette, caption: &'static str, el: El) -> El {
    col()
        .w(280.0)
        .gap(6.0)
        .child(text(caption).font(type_scale::XS).color(p.muted_fg))
        .child(el)
}

fn narrow_cell(p: &Palette, caption: &'static str, el: El) -> El {
    col()
        .w(180.0)
        .gap(6.0)
        .child(text(caption).font(type_scale::XS).color(p.muted_fg))
        .child(el)
}

/// Paint upstream's focus look onto an already-built frame for the still gallery: the border
/// becomes `--ring` and a 2 px inset ring sits inside it (the 3 px CSS ring includes the border).
fn forced_focus(p: &Palette, el: El, invalid: bool) -> El {
    let fill = field_fill(p);
    el.border(1.0, focus_border(p, fill, invalid))
        .outline(2.0, -3.0, focus_ring(p, fill, invalid))
}

/// Every variant and state, for the `ui-gallery` scenes.
pub fn story(p: &Palette) -> El {
    let empty = TextEdit::new("");
    let typed = TextEdit::new("Draft a reply");
    let focused = TextEdit::new("Draft a reply");
    let mono = TextEdit::new("GET /api/threads");
    let invalid = TextEdit::new("not-an-email");

    let sizes = row()
        .gap(12.0)
        .child(narrow_cell(
            p,
            "Compact",
            input(p, &empty)
                .size(InputSize::Compact)
                .placeholder("Compact")
                .build(),
        ))
        .child(narrow_cell(
            p,
            "Small",
            input(p, &empty)
                .size(InputSize::Sm)
                .placeholder("Small")
                .build(),
        ))
        .child(narrow_cell(
            p,
            "Large",
            input(p, &empty)
                .size(InputSize::Lg)
                .placeholder("Large")
                .build(),
        ));

    let search_addon = || icon(&SEARCH_ICON, 16.0).color(p.muted_fg).a11y_hidden();

    let groups = row()
        .gap(12.0)
        .child(cell(
            p,
            "Group: leading icon, trailing kbd",
            input_group(p, &empty)
                .placeholder("Search threads")
                .addon(AddonAlign::InlineStart, search_addon())
                .addon(
                    AddonAlign::InlineEnd,
                    kbd(p, "\u{2318}K", KbdVariant::Outline),
                )
                .build(),
        ))
        .child(cell(
            p,
            "Ghost",
            input_group(p, &empty)
                .variant(InputGroupVariant::Ghost)
                .placeholder("Filter files")
                .addon(AddonAlign::InlineStart, search_addon())
                .build(),
        ));

    let popover_and_block = row()
        .gap(12.0)
        .child(cell(
            p,
            "Popover, lg",
            input_group(p, &empty)
                .variant(InputGroupVariant::Popover)
                .size(InputGroupSize::Lg)
                .input_size(InputSize::Sm)
                .placeholder("Find in thread")
                .addon(
                    AddonAlign::InlineEnd,
                    text("1/3").font(type_scale::XS).color(p.muted_fg),
                )
                .build(),
        ))
        .child(cell(
            p,
            "Block addons, leading type",
            input_group(p, &TextEdit::new("main"))
                .placeholder("Branch")
                .addon(
                    AddonAlign::BlockStart,
                    text("Branch").font(type_scale::XS).color(p.muted_fg),
                )
                .addon(
                    AddonAlign::BlockEnd,
                    text("Used for git commands")
                        .font(type_scale::XS)
                        .color(p.muted_fg),
                )
                .build(),
        ));

    col()
        .w_full()
        .gap(14.0)
        .child(
            row()
                .gap(12.0)
                .child(cell(
                    p,
                    "Default, placeholder",
                    input(p, &empty).placeholder("Search\u{2026}").build(),
                ))
                .child(cell(p, "Typed", input(p, &typed).build())),
        )
        .child(
            row()
                .gap(12.0)
                .child(cell(
                    p,
                    "Focused",
                    forced_focus(p, input(p, &focused).build(), false),
                ))
                .child(cell(
                    p,
                    "Disabled",
                    input(p, &empty)
                        .placeholder("Disabled")
                        .disabled(true)
                        .build(),
                )),
        )
        .child(sizes)
        .child(
            row()
                .gap(12.0)
                .child(cell(
                    p,
                    "Mono, tabular",
                    input(p, &mono).font(InputFont::Mono).build(),
                ))
                .child(cell(p, "Invalid", input(p, &invalid).invalid(true).build())),
        )
        .child(groups)
        .child(popover_and_block)
}
