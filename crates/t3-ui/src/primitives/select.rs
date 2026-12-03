//! Ported from upstream `apps/web/src/components/ui/select.tsx` (T3 Code 23edd5bf83).
//!
//! A select field and the menu it opens. The desktop web app always sits above Tailwind's `sm:`
//! breakpoint, so the `sm:` half of every pair applies:
//!
//! - trigger: `default` is 32 pt tall, `compact`/`sm` 28, `lg` 36, `xs` 24; 11 pt horizontal
//!   padding (7 for `compact`/`xs`, 9 for `sm`) inside the 1 pt border; `rounded-lg` (8 pt, 6 for
//!   `compact`/`xs`); a 14 pt chevron at 70% in `--icon-muted` pulled 4 pt into the right padding.
//! - menu: the `dropdown-glass` surface (a `--popover` glass with a 1 pt
//!   `contrast-foreground/10%` border and a large soft shadow), 4 pt padding, rows 28 pt tall
//!   with 8 pt horizontal padding, `rounded-sm` (4 pt).
//! - a selected row is `foreground/8%`; the keyboard/pointer highlight is `--accent`.
//!
//! Whether the menu is open is the caller's state, as in Rune's own components: [`Select::open`]
//! draws it, [`Select::on_toggle`] opens/closes, [`Select::on_choose`] picks, and
//! [`Select::on_close`] closes on an outside press or Escape. [`Select::build`] returns the
//! trigger with the anchored popup, which belongs at the root of the view (see `El::anchored`)
//! so no scrolling ancestor clips it.

use crate::palette::over;
use crate::{Palette, type_scale};
use rune::{Align, Color, El, HasPopup, Icon, ScrollSpec, Shadow, Side, TextStyle, icon, row, text};

/// `--glass-opacity: 80%`: `dropdown-glass` mixes `--popover` 18% into `popover/80%`, an
/// 83.6% opaque surface. [`over`] flattens it onto the page behind it, as the palette does.
const GLASS_ALPHA: f32 = 0.18 + 0.82 * 0.8;

/// `selectTriggerVariants({ size })` at desktop width (`sm:` overrides).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectSize {
    Compact,
    #[default]
    Default,
    Lg,
    Sm,
    Xs,
}

/// `selectTriggerVariants({ variant })`. `Ghost` is the borderless toolbar select.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectVariant {
    #[default]
    Default,
    Ghost,
}

/// One row in the menu: the value an intent carries and the text a user reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}

impl SelectOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self { value: value.into(), label: label.into() }
    }
}

impl From<&str> for SelectOption {
    fn from(value: &str) -> Self {
        Self { value: value.into(), label: value.into() }
    }
}

impl From<String> for SelectOption {
    fn from(value: String) -> Self {
        Self { label: value.clone(), value }
    }
}

/// An entry in a menu: a group heading (`SelectGroupLabel`) or one option (`SelectItem`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectEntry {
    Group(String),
    Option(SelectOption),
}

impl From<SelectOption> for SelectEntry {
    fn from(option: SelectOption) -> Self {
        Self::Option(option)
    }
}

impl From<&str> for SelectEntry {
    fn from(value: &str) -> Self {
        Self::Option(value.into())
    }
}

/// The metrics `size` gives a trigger at desktop width.
struct Metrics {
    height: f32,
    gap: f32,
    pad_x: f32,
    radius: f32,
    font: TextStyle,
}

fn metrics(size: SelectSize) -> Metrics {
    // Tailwind resolves the base `gap-2` before each size's `gap-1`/`gap-1.5` in the generated
    // sheet, so every size keeps an 8 pt gap; the compact size's `text-xs` likewise loses to
    // the base `sm:text-sm`, as the computed styles of the real trigger show.
    match size {
        SelectSize::Compact => Metrics { height: 28.0, gap: 8.0, pad_x: 7.0, radius: 6.0, font: type_scale::SM },
        SelectSize::Default => Metrics { height: 32.0, gap: 8.0, pad_x: 11.0, radius: 8.0, font: type_scale::SM },
        SelectSize::Lg => Metrics { height: 36.0, gap: 8.0, pad_x: 11.0, radius: 8.0, font: type_scale::SM },
        SelectSize::Sm => Metrics { height: 28.0, gap: 8.0, pad_x: 9.0, radius: 8.0, font: type_scale::SM },
        SelectSize::Xs => Metrics { height: 24.0, gap: 8.0, pad_x: 7.0, radius: 6.0, font: type_scale::XS },
    }
}

/// The dark palette's canvas is true black (`--background: #000`), which is what its extra
/// dark-only rules key off here. The palette does not carry a `dark` flag.
fn is_dark(p: &Palette) -> bool {
    p.bg == Color::BLACK
}

/// `bg-background dark:bg-input/32`: light is the page itself. Dark's 3.5% white tint has no
/// palette token; `muted` is 3% white, the closest.
// TODO(t3-ui): a flattened `input/32` token for dark control fills.
fn trigger_fill(p: &Palette) -> Color {
    if is_dark(p) { p.muted } else { p.bg }
}

/// `dropdown-glass`: `--popover` at 83.6% over the page, then the 1 pt
/// `contrast-foreground/10%` border and the selected/highlighted fills layered on top.
fn menu_fill(p: &Palette) -> Color {
    over(p.bg, p.popover, GLASS_ALPHA)
}

/// [`Select::new`] and the parts it builds. The trigger goes where the field belongs; the
/// popped menu is out of flow and must be mounted at the root of the view.
pub struct Select {
    key: String,
    entries: Vec<SelectEntry>,
    selected: Option<String>,
    placeholder: String,
    label: Option<String>,
    open: bool,
    size: SelectSize,
    variant: SelectVariant,
    disabled: bool,
    highlighted: Option<String>,
    min_width: f32,
    width: Option<f32>,
    menu_width: Option<f32>,
    toggle: Option<Box<dyn FnOnce(El) -> El>>,
    close: Option<Box<dyn FnOnce(El) -> El>>,
    choose: Option<Box<dyn Fn(&str) -> Box<dyn FnOnce(El) -> El>>>,
}

impl Select {
    /// A select whose options are their own labels. `key` names the trigger and the popup.
    pub fn new(key: impl Into<String>, options: &[&str]) -> Self {
        Self {
            key: key.into(),
            entries: options.iter().map(|o| SelectEntry::Option((*o).into())).collect(),
            selected: None,
            placeholder: String::new(),
            label: None,
            open: false,
            size: SelectSize::Default,
            variant: SelectVariant::Default,
            disabled: false,
            highlighted: None,
            min_width: 144.0,
            width: None,
            menu_width: None,
            toggle: None,
            close: None,
            choose: None,
        }
    }

    /// Start a grouped list: `Select::new(..).group("Standard", &["Responsive", "Desktop"])`.
    pub fn group(mut self, label: impl Into<String>, options: &[&str]) -> Self {
        self.entries.push(SelectEntry::Group(label.into()));
        self.entries.extend(options.iter().map(|o| SelectEntry::Option((*o).into())));
        self
    }

    /// Options with distinct values and labels.
    pub fn options(mut self, options: impl IntoIterator<Item = SelectOption>) -> Self {
        self.entries.extend(options.into_iter().map(SelectEntry::Option));
        self
    }

    /// The chosen value. A missing or unknown value leaves the placeholder showing.
    pub fn selected(mut self, value: Option<impl Into<String>>) -> Self {
        self.selected = value.map(Into::into);
        self
    }

    /// `data-placeholder:text-placeholder`: shown muted in `--placeholder`.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The accessible name (`SelectPrimitive.Trigger` `aria-label`), such as "Model". Falls
    /// back to the selected label, then the placeholder.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn size(mut self, size: SelectSize) -> Self {
        self.size = size;
        self
    }

    pub fn variant(mut self, variant: SelectVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The keyboard-highlighted option (`data-highlighted`), for a menu driven by keys.
    pub fn highlighted(mut self, value: Option<impl Into<String>>) -> Self {
        self.highlighted = value.map(Into::into);
        self
    }

    /// The trigger's minimum width; the web default variant is `min-w-36` (144 pt).
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// A fixed trigger width, which the menu also takes, as upstream's
    /// `matchTriggerWidth` sizes the popup to the trigger. Without it the trigger fills its
    /// parent and the menu sizes to its labels: in that case set [`Self::menu_width`] to the
    /// field's laid-out width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The menu's width; upstream matches the trigger's width by default. `None` lets the menu
    /// size to its labels with the web `min-w-36` floor.
    pub fn menu_width(mut self, width: f32) -> Self {
        self.menu_width = Some(width);
        self
    }

    fn popup_width(&self) -> Option<f32> {
        // With a fixed width, the trigger's laid-out width is `max(width, min_width)`; upstream's
        // `matchTriggerWidth` sizes the popup to that actual anchor width.
        self.menu_width.or(self.width.map(|width| width.max(self.min_width)))
    }

    /// The press that opens or closes the menu (the menu's own state lives with the caller).
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.toggle = Some(Box::new(move |e: El| e.on_press(f)));
        self
    }

    /// Choosing an option: `f(state, value)`. The caller usually closes the menu here too.
    pub fn on_choose<S: 'static>(mut self, f: impl Fn(&mut S, &str) + Clone + 'static) -> Self {
        self.choose = Some(Box::new(move |value: &str| {
            let (f, value) = (f.clone(), value.to_owned());
            Box::new(move |e: El| e.on_press(move |s: &mut S| f(s, &value)))
        }));
        self
    }

    /// An outside press or Escape closes the menu, and focus returns to the trigger.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.close = Some(Box::new(move |e: El| e.modal(true, f)));
        self
    }

    fn popup_key(&self) -> String {
        format!("{}-popup", self.key)
    }

    fn selected_label(&self) -> Option<String> {
        let selected = self.selected.as_deref()?;
        self.entries.iter().find_map(|entry| match entry {
            SelectEntry::Option(o) if o.value == selected => Some(o.label.clone()),
            _ => None,
        })
    }

    fn accessible_name(&self) -> String {
        self.label
            .clone()
            .or_else(|| self.selected_label())
            .unwrap_or_else(|| self.placeholder.clone())
    }

    /// The trigger and, while open and enabled, the anchored popup to mount at the view root.
    pub fn build(mut self, p: &Palette) -> SelectParts {
        let toggle = self.toggle.take();
        let close = self.close.take();
        let choose = self.choose.take();

        let mut trigger = self.trigger(p);
        if !self.disabled {
            if let Some(toggle) = toggle {
                trigger = toggle(trigger);
            }
        }

        let popup = (self.open && !self.disabled).then(|| {
            let mut popup = menu_with(
                p,
                &self.entries,
                self.selected.as_deref(),
                self.highlighted.as_deref(),
                self.popup_width(),
                choose.as_deref(),
            )
            .key(self.popup_key())
            .role("listbox")
            .label(self.accessible_name())
            .focus_group()
            .focus_return(self.key.clone())
            .anchored_fit(self.key.clone(), Side::Bottom, Align::Start, 4.0)
            .anchored_round();
            if let Some(close) = close {
                popup = close(popup);
            }
            popup
        });
        SelectParts { trigger, popup }
    }

    /// The trigger alone (`SelectTrigger`), without press handlers.
    fn trigger(&self, p: &Palette) -> El {
        let m = metrics(self.size);
        let label = self.selected_label();
        let placeholder = label.is_none();
        let value = label.clone().unwrap_or_else(|| self.placeholder.clone());
        let ghost = self.variant == SelectVariant::Ghost;
        let fill = if ghost { Color::TRANSPARENT } else { trigger_fill(p) };
        // In dark the border is `white/11%`, composited over the control's own fill (not the
        // page, which is what `p.input` is flattened onto).
        let border = if ghost {
            Color::TRANSPARENT
        } else if is_dark(p) {
            over(fill, Color::WHITE, 0.11)
        } else {
            p.input
        };
        let ink = if ghost || placeholder { p.muted_fg } else { p.fg };
        let mut value_text = text(value)
            .key("value")
            .font(m.font)
            .color(ink)
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .truncate()
            .a11y_hidden();
        if ghost {
            // Ghost is `text-secondary-label` at rest and `text-foreground` while hovered or
            // pressed; the trigger is the hover group the value text reads.
            value_text = value_text.group_color(p.fg);
        }

        let mut t = row()
            .key(self.key.clone())
            .role("combobox")
            .label(self.accessible_name())
            .expanded(self.open)
            .has_popup(HasPopup::Listbox)
            .focusable(!self.disabled)
            .min_w(self.min_width)
            .h(m.height)
            .px(m.pad_x)
            .gap(m.gap)
            .radius(m.radius)
            .border(1.0, border)
            .border_layout()
            .justify_between()
            .center_y()
            .fill(fill)
            .child(value_text)
            .child(
                icon(&CHEVRON_DOWN, 14.0)
                    .key("chevron")
                    .color(p.muted_fg)
                    .opacity(0.7)
                    .mr(-4.0)
                    .a11y_hidden(),
            );
        t = match self.width {
            Some(width) => t.w(width),
            None => t.w_full(),
        };
        if self.open {
            t = t.controls(self.popup_key());
        }
        if let Some(label) = label {
            t = t.a11y_value(label);
        }
        if self.disabled {
            return t.disabled(true).opacity(0.64);
        }
        if ghost {
            // `hover:bg-accent` (and `data-pressed:bg-accent`) with `focus-visible:ring-2
            // ring-inset` in the full `--ring`.
            t.hover_fill(p.accent)
                .press_fill(p.accent)
                .hover_group()
                .focus_ring(2.0, -2.0, p.primary)
        } else {
            // `shadow-xs/5` plus the `before:` inset hairline, dropped while focus is inside.
            // `focus-visible:ring-[3px] ring-inset` is `--ring` at the class's 24% opacity.
            let mut t = t
                .box_shadow(Shadow { y: 1.0, blur: 2.0, color: Color::BLACK.alpha(0.05), ..Shadow::default() })
                .focus_border(p.primary)
                .focus_ring(3.0, -3.0, p.primary.alpha(0.24))
                .focus_within_flat();
            t = if is_dark(p) {
                t.box_shadow(Shadow {
                    y: -1.0,
                    color: Color::WHITE.alpha(0.06),
                    inset: true,
                    ..Shadow::default()
                })
            } else {
                t.box_shadow(Shadow {
                    y: 1.0,
                    color: Color::BLACK.alpha(0.04),
                    inset: true,
                    ..Shadow::default()
                })
            };
            t
        }
    }
}

/// The result of [`Select::build`]: the field, and the open menu if there is one.
pub struct SelectParts {
    /// The `combobox` trigger, to place in the layout.
    pub trigger: El,
    /// The `listbox`, positioned against the trigger. Mount it at the view root: an anchored
    /// overlay inside a clipped or scrolling ancestor gets cut off.
    pub popup: Option<El>,
}

type Choose = dyn Fn(&str) -> Box<dyn FnOnce(El) -> El>;

/// The `dropdown-glass` menu surface and its list, unanchored. `width` is the popup width;
/// `None` sizes to the labels. Each option row gets its choose handler when one is given.
fn menu_with(
    p: &Palette,
    entries: &[SelectEntry],
    selected: Option<&str>,
    highlighted: Option<&str>,
    width: Option<f32>,
    choose: Option<&Choose>,
) -> El {
    let fill = menu_fill(p);
    let border = over(fill, p.fg, 0.1);
    let total = entries.iter().filter(|e| matches!(e, SelectEntry::Option(_))).count();
    let mut index = 0;
    let mut list = rune::col()
        .key("list")
        .padding(4.0)
        .items_stretch()
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec::default());
    for entry in entries {
        match entry {
            SelectEntry::Group(label) => list = list.child(group_label(p, label.clone())),
            SelectEntry::Option(option) => {
                index += 1;
                let mut option_row = item(
                    p,
                    option,
                    index,
                    total,
                    selected == Some(option.value.as_str()),
                    highlighted == Some(option.value.as_str()),
                    fill,
                );
                if let Some(choose) = choose {
                    option_row = choose(option.value.as_str())(option_row);
                }
                list = list.child(option_row);
            }
        }
    }
    let surface = rune::col()
        .items_stretch()
        .shrink()
        .min_h(0.0)
        .fill(fill)
        .border(1.0, border)
        .border_layout()
        .radius(8.0)
        // `0 16px 40px -18px black/55%`, or `0 18px 44px -18px black/80%` in dark.
        .box_shadow(Shadow {
            y: if is_dark(p) { 18.0 } else { 16.0 },
            blur: if is_dark(p) { 44.0 } else { 40.0 },
            spread: -18.0,
            color: Color::BLACK.alpha(if is_dark(p) { 0.8 } else { 0.55 }),
            ..Shadow::default()
        })
        .child(list);
    match width {
        Some(width) => surface.w(width),
        None => surface.min_w(144.0).w_fit(),
    }
}

/// `SelectItem`: a 28 pt row in `--foreground`, `rounded-sm`, `px-2 py-1`. The selected row is
/// `foreground/8%`; the highlighted row is `--accent` and wins when both apply.
fn item(
    p: &Palette,
    option: &SelectOption,
    position: usize,
    size: usize,
    selected: bool,
    highlighted: bool,
    surface: Color,
) -> El {
    let mut option_row = row()
        .key(format!("option{position}"))
        .role("option")
        .label(option.label.clone())
        .focusable(true)
        .focus_selected(selected)
        .position_in_set(position, size)
        .min_h(28.0)
        .px(8.0)
        .py(4.0)
        .radius(4.0)
        .center_y()
        .child(
            text(option.label.clone())
                .font(type_scale::SM)
                .color(p.fg)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .a11y_hidden(),
        );
    if highlighted {
        // `data-highlighted:bg-accent`: light's `--accent` is zinc-100. Dark's accent is white
        // at 4%, so it has to be flattened onto this glass, not taken as `p.accent` (which is
        // flattened onto the page behind the menu).
        let highlight = if is_dark(p) { over(surface, p.fg, 0.04) } else { p.accent };
        option_row = option_row.fill(highlight).focus_highlight(highlight);
    } else if selected {
        option_row = option_row.fill(over(surface, p.fg, 0.08));
    } else {
        option_row = option_row.fill(Color::TRANSPARENT);
    }
    option_row
}

/// `SelectGroupLabel`: `px-2 py-1.5 font-medium text-muted-foreground text-xs`.
fn group_label(p: &Palette, label: impl Into<String>) -> El {
    let label = label.into();
    row()
        .key(format!("group/{label}"))
        .role("presentation")
        .px(8.0)
        .py(6.0)
        .min_h(28.0)
        .center_y()
        .child(text(label).font(type_scale::XS_MEDIUM).color(p.muted_fg))
}

/// Lucide `chevron-down`: `SelectTrigger`'s affordance.
static CHEVRON_DOWN: Icon = Icon {
    name: "select-chevron-down",
    view: 24.0,
    body: r#"<path d="m6 9 6 6 6-6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The trigger sizes, then the ghost/disabled/empty states, then an open menu: the chosen
/// option reads in the closed field and in the selected row.
pub fn story(p: &Palette) -> El {
    let sizes = row()
        .gap(8.0)
        .center_y()
        .child(
            Select::new("select/story/xs", &["Sonnet"])
                .size(SelectSize::Xs)
                .placeholder("Select model")
                .min_width(0.0)
                .width(120.0)
                .build(p)
                .trigger,
        )
        .child(
            Select::new("select/story/sm", &["Sonnet"])
                .size(SelectSize::Sm)
                .selected(Some("Sonnet"))
                .min_width(0.0)
                .width(120.0)
                .build(p)
                .trigger,
        )
        .child(
            Select::new("select/story/compact", &["Sonnet"])
                .size(SelectSize::Compact)
                .selected(Some("Sonnet"))
                .disabled(true)
                .min_width(0.0)
                .width(120.0)
                .build(p)
                .trigger,
        )
        .child(
            Select::new("select/story/lg", &["Sonnet"])
                .size(SelectSize::Lg)
                .selected(Some("Sonnet"))
                .min_width(0.0)
                .width(120.0)
                .build(p)
                .trigger,
        )
        .child(
            Select::new("select/story/ghost", &["Sonnet"])
                .size(SelectSize::Default)
                .variant(SelectVariant::Ghost)
                .selected(Some("Sonnet"))
                .min_width(0.0)
                .width(120.0)
                .build(p)
                .trigger,
        );

    let open = row()
        .gap(12.0)
        .items_stretch()
        .child(
            Select::new("select/story/open", &["Sonnet", "Opus", "Haiku"])
                .selected(Some("Opus"))
                .open(true)
                .min_width(0.0)
                .width(240.0)
                .build(p)
                .trigger,
        )
        .child(menu_with(
            p,
            &[
                SelectEntry::Group("Models".into()),
                SelectEntry::Option("Opus".into()),
                SelectEntry::Option("Haiku".into()),
            ],
            Some("Opus"),
            Some("Haiku"),
            Some(240.0),
            None,
        ));

    rune::col().gap(8.0).child(sizes).child(open)
}
