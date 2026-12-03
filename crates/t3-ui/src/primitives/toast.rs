//! Toast stack, ported from upstream `apps/web/src/components/ui/toast.tsx` and
//! `toast.logic.ts` (T3 Code 23edd5bf83).
//!
//! What a user sees: a 360 pt card in the top-right corner carrying a type icon, a medium title,
//! a muted description and optional trailing controls; a round close orb hangs off its top-right
//! corner. New toasts stack behind the frontmost one, each 10% smaller and 12 pt lower with its
//! content hidden. `build_visible_toast_layout` is the stacking order from `toast.logic.ts`.
//!
//! The card is upstream's `dropdown-glass` surface flattened onto the page, as the palette does
//! for every translucent CSS colour. Base UI's provider defaults (limit 3, 5000 ms timeout) and
//! `ThreadToastVisibleAutoDismiss`'s visible-time-only timer are ported as plain data.

use crate::palette::over;
use crate::{Palette, type_scale};
use rune::machine::{Attempt, Effects, Seq};
use rune::{Color, El, Icon, ScrollSpec, Shadow, TextStyle, col, el, icon, row, text};

/// Base UI's `Toast.Provider` defaults: 3 visible toasts and a 5000 ms auto-dismiss timeout.
pub const TOAST_LIMIT: usize = 3;
pub const DEFAULT_TIMEOUT_MS: f64 = 5000.0;
/// `max-w-90`: the viewport's widest column, 22.5 rem.
pub const TOAST_MAX_WIDTH: f32 = 360.0;
/// `--toast-gap` and `--toast-peek` at the default spacing: 12 pt (`--spacing(3)`).
pub const TOAST_GAP: f32 = 12.0;
/// `ERROR_DESCRIPTION_CLAMP_MIN_CHARS`: long error descriptions clamp to four lines.
pub const ERROR_DESCRIPTION_CLAMP_MIN_CHARS: usize = 180;

// `text-sm` is 14/20 and `text-xs` is 12/16 on the web; `type_scale` carries the sizes only.
// TODO(t3-ui): text-sm's 1.25rem line height and text-xs's 1rem line height.
const SM: TextStyle = type_scale::SM.lh(20.0);
const SM_MEDIUM: TextStyle = type_scale::SM_MEDIUM.lh(20.0);
const XS_MEDIUM: TextStyle = type_scale::XS_MEDIUM.lh(16.0);

/// `Toast.Root`'s `data-type`: which icon and colour the toast carries. `None` draws no icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastType {
    Error,
    Info,
    Loading,
    Success,
    Warning,
}

/// `ThreadToastData.actionLayout`: `StackedEnd` puts actions on their own row under the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastActionLayout {
    #[default]
    Inline,
    StackedEnd,
}

/// The `buttonVariants` variants a toast action can use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastActionVariant {
    #[default]
    Default,
    Secondary,
    Outline,
    Ghost,
    Destructive,
    DestructiveOutline,
}

/// One toast, as `toastManager.add` describes it. Arbitrary `leadingIcon` nodes, additional
/// actions and swipe data are not data rt3c has yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToastSpec {
    pub kind: Option<ToastType>,
    pub title: String,
    pub description: Option<String>,
    /// `actionProps.children`; an empty label is invisible, as upstream treats empty children.
    pub action: Option<String>,
    pub action_variant: ToastActionVariant,
    pub action_layout: ToastActionLayout,
    /// `data.secondaryActionProps.children`, shown before the main action.
    pub secondary_action: Option<String>,
    pub secondary_action_variant: ToastActionVariant,
    /// `data.hideCopyButton`: error descriptions otherwise grow a copy button.
    pub hide_copy_button: bool,
    /// `data.expandableContent`: a collapsible detail panel below the description.
    pub details: Option<String>,
    pub details_open: bool,
}

impl ToastSpec {
    pub fn new(title: impl Into<String>) -> Self { Self { title: title.into(), ..Self::default() } }
    pub fn kind(mut self, kind: ToastType) -> Self { self.kind = Some(kind); self }
    pub fn description(mut self, description: impl Into<String>) -> Self { self.description = Some(description.into()); self }
    pub fn action(mut self, action: impl Into<String>) -> Self { self.action = Some(action.into()); self }
    pub fn action_variant(mut self, variant: ToastActionVariant) -> Self { self.action_variant = variant; self }
    /// `stackedThreadToast`: `actionLayout: "stacked-end"`.
    pub fn stacked(mut self) -> Self { self.action_layout = ToastActionLayout::StackedEnd; self }
    pub fn secondary_action(mut self, action: impl Into<String>) -> Self { self.secondary_action = Some(action.into()); self }
    pub fn secondary_action_variant(mut self, variant: ToastActionVariant) -> Self { self.secondary_action_variant = variant; self }
    pub fn hide_copy_button(mut self) -> Self { self.hide_copy_button = true; self }
    pub fn details(mut self, details: impl Into<String>) -> Self { self.details = Some(details.into()); self }
    pub fn details_open(mut self) -> Self { self.details_open = true; self }
}

/// One stack entry: its toast, the measured height (None before layout) and exit state.
#[derive(Clone, Debug, PartialEq)]
pub struct ToastStackItem {
    pub toast: ToastSpec,
    pub height: Option<f32>,
    pub ending: bool,
}

impl ToastStackItem {
    pub fn new(toast: ToastSpec, height: f32) -> Self { Self { toast, height: Some(height), ending: false } }
}

/// `hasVisibleToastAction`: Base UI clears actions with empty children rather than `undefined`.
pub fn has_visible_toast_action(action: Option<&str>) -> bool {
    !matches!(action, None | Some(""))
}

/// `shouldHideCollapsedToastContent`: every toast behind the frontmost one hides its content.
pub fn should_hide_collapsed_toast_content(index: usize, count: usize) -> bool {
    count > 1 && index > 0
}

/// The layout inputs `buildVisibleToastLayout` reads from a toast.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ToastLayoutInput {
    pub height: Option<f32>,
    pub ending: bool,
}

/// One `VisibleToastLayoutItem`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisibleToastLayoutItem {
    pub visible_index: usize,
    pub offset_y: f32,
}

/// `buildVisibleToastLayout`'s result: where each toast sits while the stack is collapsed, and
/// the height the frontmost live toast gives the rest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VisibleToastLayout {
    pub frontmost_height: f32,
    pub items: Vec<VisibleToastLayoutItem>,
}

/// The stacking order from `toast.logic.ts`. An ending toast keeps a place in the full sequence
/// but does not consume a live index or offset, so the live toasts behind it close up.
pub fn build_visible_toast_layout(toasts: &[ToastLayoutInput]) -> VisibleToastLayout {
    let (mut full_index, mut full_y, mut live_index, mut live_y) = (0, 0.0, 0, 0.0);
    let items = toasts
        .iter()
        .map(|toast| {
            let height = normalize_toast_height(toast.height);
            let item = if toast.ending {
                VisibleToastLayoutItem { visible_index: full_index, offset_y: full_y }
            } else {
                let item = VisibleToastLayoutItem { visible_index: live_index, offset_y: live_y };
                live_index += 1;
                live_y += height;
                item
            };
            full_index += 1;
            full_y += height;
            item
        })
        .collect();
    let frontmost_height = toasts
        .iter()
        .find(|toast| !toast.ending)
        .map_or(0.0, |toast| normalize_toast_height(toast.height));
    VisibleToastLayout { frontmost_height, items }
}

fn normalize_toast_height(height: Option<f32>) -> f32 {
    match height {
        Some(height) if height.is_finite() && height > 0.0 => height,
        _ => 0.0,
    }
}

/// `ScopedThreadRef` from `@t3tools/contracts`, without the wire types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastThreadRef {
    pub environment_id: String,
    pub thread_id: String,
}

/// `ThreadToastData`'s thread scoping fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToastScope {
    pub thread_ref: Option<ToastThreadRef>,
    pub thread_id: Option<String>,
}

/// `shouldRenderThreadScopedToast`: a toast about another thread stays hidden until that thread
/// is open. Toasts without a thread are global.
pub fn should_render_thread_scoped_toast(data: Option<&ToastScope>, active: Option<&ToastThreadRef>) -> bool {
    let Some(data) = data else { return true };
    if let Some(thread_ref) = &data.thread_ref {
        return active.is_some_and(|active| {
            thread_ref.environment_id == active.environment_id && thread_ref.thread_id == active.thread_id
        });
    }
    match &data.thread_id {
        Some(thread_id) => active.is_some_and(|active| &active.thread_id == thread_id),
        None => true,
    }
}

/// `errorDescriptionClampClass`: error descriptions of 180 UTF-16 code units or more clamp to
/// four lines, as `line-clamp-4` does.
pub fn error_description_clamps(kind: Option<ToastType>, description: Option<&str>) -> bool {
    kind == Some(ToastType::Error)
        && description.is_some_and(|d| d.encode_utf16().count() >= ERROR_DESCRIPTION_CLAMP_MIN_CHARS)
}

/// The state `ThreadToastVisibleAutoDismiss` counts down in. A toast whose
/// `dismissAfterVisibleMs` is unset or not positive never enters the machine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum VisibleDismiss {
    /// No explicit visible-time timeout.
    #[default]
    Off,
    /// Time left, not running (hidden, unfocused, or unmounted).
    Paused { remaining_ms: f64 },
    Running { attempt: Attempt, remaining_ms: f64, started_ms: f64 },
    /// The visible time ran out; the caller closes the toast once.
    Elapsed,
}

/// Inputs to [`step_visible_dismiss`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VisibleDismissEvent {
    /// Start with the toast's `dismissAfterVisibleMs`.
    Start { timeout_ms: f64 },
    /// `visibilitychange`, `focus` or `blur`: `visible` is `document.visibilityState ===
    /// "visible" && document.hasFocus()`.
    Sync { visible: bool, now_ms: f64 },
    /// The timer the caller scheduled at `WakeAt` came back.
    Due { attempt: Attempt, now_ms: f64 },
    /// The toast unmounted: pause and keep the remaining time for a remount.
    Unmount { now_ms: f64 },
}

/// What [`step_visible_dismiss`] asks the caller to do: schedule the timer it names, or close.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VisibleDismissEffect {
    WakeAt { attempt: Attempt, at_ms: f64 },
    Close,
}

/// The port of `ThreadToastVisibleAutoDismiss`: a timer that runs only while the document is
/// visible and the window has focus. `Start` seeds it; `Sync` starts or pauses it; `Due` closes
/// it once. Pausing subtracts only the visible elapsed time.
pub fn step_visible_dismiss(
    seq: &mut Seq,
    state: &mut VisibleDismiss,
    event: VisibleDismissEvent,
) -> Effects<VisibleDismissEffect> {
    use VisibleDismiss as S;
    use VisibleDismissEvent as E;
    match (*state, event) {
        (_, E::Start { timeout_ms }) => {
            *state = if timeout_ms.is_finite() && timeout_ms > 0.0 {
                S::Paused { remaining_ms: timeout_ms }
            } else {
                S::Off
            };
            Effects::none()
        }
        (S::Paused { remaining_ms }, E::Sync { visible: true, now_ms }) => {
            if remaining_ms <= 0.0 {
                *state = S::Elapsed;
                return Effects::one(VisibleDismissEffect::Close);
            }
            let attempt = seq.next();
            *state = S::Running { attempt, remaining_ms, started_ms: now_ms };
            Effects::one(VisibleDismissEffect::WakeAt { attempt, at_ms: now_ms + remaining_ms })
        }
        (S::Running { remaining_ms, started_ms, .. }, E::Sync { visible: false, now_ms })
        | (S::Running { remaining_ms, started_ms, .. }, E::Unmount { now_ms }) => {
            *state = S::Paused {
                remaining_ms: (remaining_ms - (now_ms - started_ms).max(0.0)).max(0.0),
            };
            Effects::none()
        }
        (
            S::Running { attempt: running, remaining_ms, started_ms },
            E::Due { attempt, now_ms },
        ) if running == attempt && now_ms >= started_ms + remaining_ms => {
            *state = S::Elapsed;
            Effects::one(VisibleDismissEffect::Close)
        }
        _ => Effects::none(),
    }
}

// ---------------------------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------------------------

/// One toast card. In a stack, use [`toast_stack`] so its position and scale come from the
/// measured layout.
pub fn toast(p: &Palette, spec: &ToastSpec) -> El {
    toast_card(p, spec, false)
}

/// A collapsed (or expanded) top-right stack, newest first. Heights are what Base UI measures;
/// a view cannot measure itself, so the story supplies them.
pub fn toast_stack(p: &Palette, items: &[ToastStackItem], expanded: bool) -> El {
    let inputs: Vec<_> = items
        .iter()
        .map(|item| ToastLayoutInput { height: item.height, ending: item.ending })
        .collect();
    let layout = build_visible_toast_layout(&inputs);
    let mut extent = 0.0_f32;
    let mut stack = el()
        .key("toast-stack")
        .w(TOAST_MAX_WIDTH)
        .role("region")
        .label("Notifications");

    for (position, item) in items.iter().enumerate() {
        let layout_item = layout.items[position];
        let index = layout_item.visible_index;
        let own_height = normalize_toast_height(item.height);
        let scale = if expanded { 1.0 } else { (1.0 - index as f32 * 0.1).max(0.0) };
        // `--toast-calc-height`: collapsed cards behind the front clamp to its height; the front
        // card takes the taller of the two.
        let height = if expanded {
            own_height
        } else if index == 0 {
            own_height.max(layout.frontmost_height)
        } else {
            layout.frontmost_height
        };
        // Collapsed: `translateY(index * peek + shrink * calc-height)` about the top edge, so
        // each card peeks 12 pt below the one in front. Expanded: the full offset sequence.
        let y = if expanded {
            layout_item.offset_y + index as f32 * TOAST_GAP
        } else {
            index as f32 * TOAST_GAP + (1.0 - scale) * height
        };
        extent = extent.max(y + height * scale);

        let hide_content = !expanded && should_hide_collapsed_toast_content(index, layout.items.len());
        let mut card = toast_card(p, &item.toast, hide_content)
            .key(format!("toast-stack/{position}"))
            .absolute(0.0, y)
            .w(TOAST_MAX_WIDTH)
            .h(height)
            .origin(0.5, 0.0)
            .scale(scale)
            .paint_order(9999 - index as i16);
        // `data-ending-style` / `data-limited`: kept mounted but invisible.
        if item.ending || position >= TOAST_LIMIT {
            card = card.opacity(0.0);
        }
        stack = stack.child(card);
    }

    // Tree order stays newest first; `paint_order` stacks the cards so the frontmost is on top.
    stack.h(extent)
}

fn toast_card(p: &Palette, spec: &ToastSpec, hide_content: bool) -> El {
    let has_action = has_visible_toast_action(spec.action.as_deref());
    let has_secondary = spec.secondary_action.as_deref().is_some_and(|label| !label.is_empty());
    let copy_error = spec.kind == Some(ToastType::Error) && spec.description.is_some() && !spec.hide_copy_button;
    let has_trailing = copy_error || has_action || has_secondary;
    let stacked = spec.action_layout == ToastActionLayout::StackedEnd && has_action;

    let fill = toast_fill(p);
    let ring = over(fill, p.fg, 0.10);
    let mut root = el()
        .w(TOAST_MAX_WIDTH)
        .radius(8.0)
        .fill(fill)
        .border(1.0, ring)
        .border_layout()
        .box_shadow(Shadow {
            y: 20.0, blur: 25.0, spread: -5.0, color: Color::BLACK.alpha(0.25), ..Shadow::default()
        })
        .box_shadow(Shadow {
            y: 8.0, blur: 10.0, spread: -6.0, color: Color::BLACK.alpha(0.25), ..Shadow::default()
        })
        .role("dialog")
        .label(spec.title.clone());

    let mut content = if stacked {
        col().w_full().pl(14.0).pr(14.0).pt(10.0).pb(10.0).gap(8.0)
    } else {
        row()
            .w_full()
            .pl(14.0)
            .pr(if has_trailing { 24.0 } else { 14.0 })
            .pt(12.0)
            .pb(12.0)
            .gap(6.0)
            .center_y()
    };
    if hide_content {
        content = content.opacity(0.0);
    }

    content = content.child(toast_body(p, spec, stacked, has_trailing));
    if has_trailing {
        let mut controls = row().gap(6.0);
        if stacked {
            controls = controls.w_full().flex_wrap().justify_end();
        }
        if copy_error {
            controls = controls.child(copy_error_button(p));
        }
        if has_secondary {
            controls = controls.child(action_button(
                p,
                spec.secondary_action.as_deref().unwrap_or_default(),
                spec.secondary_action_variant,
            ));
        }
        if has_action {
            controls = controls.child(action_button(
                p,
                spec.action.as_deref().unwrap_or_default(),
                spec.action_variant,
            ));
        }
        content = content.child(controls);
    }

    root = root.child(content);
    root.child(close_button(p))
}

fn toast_body(p: &Palette, spec: &ToastSpec, stacked: bool, has_trailing: bool) -> El {
    let mut body = if stacked {
        col().w_full().pr(20.0).gap(2.0).min_w(0.0)
    } else {
        col().grow(1.0).gap(2.0).min_w(0.0)
    };

    let mut title_row = row().gap(8.0).min_w(0.0);
    if !stacked && !has_trailing {
        title_row = title_row.pr(24.0);
    }
    if let Some(kind) = spec.kind {
        title_row = title_row.child(el().w(16.0).h(20.0).center().child(type_icon(p, kind)));
    }
    body = body.child(title_row.child(
        text(spec.title.clone()).font(SM_MEDIUM).color(p.fg).wrap().grow(1.0).min_w(0.0),
    ));

    if let Some(description) = &spec.description {
        let mut description_el = text(description.clone()).font(SM).color(p.muted_fg).wrap().min_w(0.0);
        if error_description_clamps(spec.kind, spec.description.as_deref()) {
            description_el = description_el.max_lines(4);
        }
        body = body.child(description_el);
    }
    if let Some(details) = &spec.details {
        body = body.child(expandable_trigger(p, spec.details_open));
        if spec.details_open {
            body = body.child(details_panel(p, details));
        }
    }
    body
}

fn details_panel(p: &Palette, details: &str) -> El {
    // `mt-2 max-h-40 overflow-y-auto overscroll-contain pr-0.5 select-text`.
    col()
        .w_full()
        .min_h(0.0)
        .pt(8.0)
        .pr(2.0)
        .max_h(160.0)
        .scroll(ScrollSpec::default())
        .child(text(details.to_owned()).font(SM).color(p.muted_fg).wrap().min_w(0.0))
}

fn expandable_trigger(p: &Palette, open: bool) -> El {
    let label = if open { "Hide details" } else { "Show details" };
    row()
        .w_fit()
        .h(20.0)
        .center_y()
        .gap(4.0)
        .role("button")
        .label(label)
        .focusable(true)
        .hover_group()
        .child(detail_chevron(p, open))
        .child(text(label).font(XS_MEDIUM).color(p.muted_fg).group_color(p.fg))
}

fn detail_chevron(p: &Palette, open: bool) -> El {
    icon(if open { &CHEVRON_UP } else { &CHEVRON_DOWN }, 14.0)
        .color(p.muted_fg)
        .opacity(0.8)
        .icon_stroke_scale(1.125)
        .group_color(p.fg)
}

fn close_button(p: &Palette) -> El {
    let fill = toast_fill(p);
    let orb_fill = over(fill, p.popover, 0.92);
    // `border-border/60`, flattened from the foreground so it stays visible over the card.
    let orb_ring = over(orb_fill, p.fg, 0.048);
    el()
        .key("toast-close")
        .pin(None, Some(-6.0), Some(-6.0), None)
        .size(24.0, 24.0)
        .radius(12.0)
        .center()
        .fill(orb_fill)
        .border(1.0, orb_ring)
        .border_layout()
        .shadow(1.0, 3.0, Color::BLACK.alpha(0.1))
        .shadow(1.0, 2.0, Color::BLACK.alpha(0.1))
        .role("button")
        .label("Dismiss notification")
        .focusable(true)
        .hover_group()
        .child(icon(&X, 12.0).color(p.muted_fg).group_color(p.fg).icon_stroke_scale(1.125))
}

fn copy_error_button(p: &Palette) -> El {
    el()
        .key("toast-copy")
        .size(20.0, 20.0)
        .radius(4.0)
        .center()
        .role("button")
        .label("Copy error")
        .focusable(true)
        .hover_fill(p.accent)
        .hover_group()
        .child(icon(&COPY, 12.0).color(p.muted_fg).opacity(0.8).group_color(p.fg))
}

fn action_button(p: &Palette, label: &str, variant: ToastActionVariant) -> El {
    let (fill, fg, border, highlighted) = match variant {
        ToastActionVariant::Default => (p.primary, p.primary_fg, p.primary, true),
        ToastActionVariant::Secondary => (p.secondary, p.secondary_fg, Color::TRANSPARENT, false),
        // `outline`: `border-input bg-popover`; dark's `bg-input/32` tint is not a palette token.
        ToastActionVariant::Outline => (p.popover, p.fg, p.input, false),
        ToastActionVariant::Ghost => (Color::TRANSPARENT, p.fg, Color::TRANSPARENT, false),
        ToastActionVariant::Destructive => (p.destructive, Color::WHITE, p.destructive, true),
        ToastActionVariant::DestructiveOutline => (p.popover, p.destructive, p.input, false),
    };
    let mut button = el()
        .h(24.0)
        .px(7.0)
        .center()
        .radius(8.0)
        .fill(fill)
        .border(1.0, border)
        .border_layout()
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .child(text(label.to_owned()).font(XS_MEDIUM).color(fg));
    if highlighted {
        button = button.box_shadow(Shadow {
            y: 1.0, color: over(fill, Color::WHITE, 0.16), inset: true, ..Shadow::default()
        });
    }
    button
}

fn type_icon(p: &Palette, kind: ToastType) -> El {
    let (glyph, color) = match kind {
        ToastType::Error => (&CIRCLE_ALERT, p.destructive),
        // TODO(t3-ui): --info (blue-500), --success (emerald-500) and --warning (amber-500).
        ToastType::Info => (&INFO, p.primary),
        ToastType::Success => (&CIRCLE_CHECK, p.primary),
        ToastType::Warning => (&TRIANGLE_ALERT, p.destructive),
        ToastType::Loading => (&LOADER_CIRCLE, p.muted_fg),
    };
    let el = icon(glyph, 16.0).color(color);
    if kind == ToastType::Loading {
        el.opacity(0.8).role("status").label("Loading")
    } else {
        el
    }
}

/// The `dropdown-glass` fill over the page: popover at 80% inside another 18% mix, flattened to
/// one opaque colour as the palette does for every translucent CSS surface.
fn toast_fill(p: &Palette) -> Color {
    over(p.bg, p.popover, 0.836)
}

// ---------------------------------------------------------------------------------------------
// Story
// ---------------------------------------------------------------------------------------------

/// Every toast type, both action layouts, the error copy button, a details panel and a
/// three-deep collapsed stack.
pub fn story(p: &Palette) -> El {
    let examples = [
        ToastSpec::new("Copied thread link").kind(ToastType::Info),
        ToastSpec::new("Project added").kind(ToastType::Success).description("acme-web is ready to use."),
        ToastSpec::new("Failed to copy").kind(ToastType::Error).description("Clipboard API is unavailable."),
        ToastSpec::new("Couldn't connect to the environment")
            .kind(ToastType::Error)
            .description("The environment did not respond.")
            .action("Retry")
            .stacked(),
        ToastSpec::new("Connection lost")
            .kind(ToastType::Warning)
            .description("Reconnecting to the server…")
            .action("Reconnect")
            .stacked()
            .secondary_action("Dismiss")
            .secondary_action_variant(ToastActionVariant::Ghost),
        ToastSpec::new("Starting the dev server…")
            .kind(ToastType::Loading)
            .description("This can take a moment.")
            .action("Cancel")
            .stacked()
            .action_variant(ToastActionVariant::Outline),
        ToastSpec::new("Update available")
            .kind(ToastType::Info)
            .description("A newer version of T3 Code is ready.")
            .details("Restart T3 Code to finish updating. Open threads are kept."),
    ];

    let mut list = col().key("toast-story").gap(12.0).w(TOAST_MAX_WIDTH);
    for spec in &examples {
        list = list.child(toast(p, spec));
    }

    // Title-only toasts measure 46 pt: 12 pt padding above and below a 20 pt line, plus borders.
    let stack = [
        ToastStackItem::new(ToastSpec::new("Project added").kind(ToastType::Success), 46.0),
        ToastStackItem::new(ToastSpec::new("Copied thread link").kind(ToastType::Info), 46.0),
        ToastStackItem::new(ToastSpec::new("Connection lost").kind(ToastType::Warning), 46.0),
    ];
    list.child(toast_stack(p, &stack, false))
}

// ---------------------------------------------------------------------------------------------
// Icons: lucide-react at its 24-unit grid, stroked in the element's colour.
// ---------------------------------------------------------------------------------------------

static CIRCLE_ALERT: Icon = Icon {
    name: "toast-circle-alert", view: 24.0,
    body: r#"<circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2" fill="none"/><path d="M12 8v4M12 16h.01" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static INFO: Icon = Icon {
    name: "toast-info", view: 24.0,
    body: r#"<circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2" fill="none"/><path d="M12 16v-4M12 8h.01" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static CIRCLE_CHECK: Icon = Icon {
    name: "toast-circle-check", view: 24.0,
    body: r#"<circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2" fill="none"/><path d="m9 12 2 2 4-4" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static TRIANGLE_ALERT: Icon = Icon {
    name: "toast-triangle-alert", view: 24.0,
    body: r#"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 9v4M12 17h.01" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static LOADER_CIRCLE: Icon = Icon {
    name: "toast-loader-circle", view: 24.0,
    body: r#"<path d="M21 12a9 9 0 1 1-6.219-8.56" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static X: Icon = Icon {
    name: "toast-x", view: 24.0,
    body: r#"<path d="M18 6 6 18M6 6l12 12" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static COPY: Icon = Icon {
    name: "toast-copy", view: 24.0,
    body: r#"<rect x="8" y="8" width="14" height="14" rx="2" ry="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static CHEVRON_DOWN: Icon = Icon {
    name: "toast-chevron-down", view: 24.0,
    body: r#"<path d="m6 9 6 6 6-6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static CHEVRON_UP: Icon = Icon {
    name: "toast-chevron-up", view: 24.0,
    body: r#"<path d="m18 15-6-6-6 6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

#[cfg(test)]
mod tests {
    use super::*;
    fn input(height: Option<f32>, ending: bool) -> ToastLayoutInput { ToastLayoutInput { height, ending } }
    fn pairs(layout: &VisibleToastLayout) -> Vec<(usize, f32)> {
        layout.items.iter().map(|i| (i.visible_index, i.offset_y)).collect()
    }
    fn effects(effects: Effects<VisibleDismissEffect>) -> Vec<VisibleDismissEffect> { effects.into_iter().collect() }
    fn sync(seq: &mut Seq, state: &mut VisibleDismiss, visible: bool, now_ms: f64) -> Vec<VisibleDismissEffect> {
        effects(step_visible_dismiss(seq, state, VisibleDismissEvent::Sync { visible, now_ms }))
    }
    fn due(seq: &mut Seq, state: &mut VisibleDismiss, attempt: Attempt, now_ms: f64) -> Vec<VisibleDismissEffect> {
        effects(step_visible_dismiss(seq, state, VisibleDismissEvent::Due { attempt, now_ms }))
    }
    fn wake(effects: &[VisibleDismissEffect]) -> (Attempt, f64) {
        let VisibleDismissEffect::WakeAt { attempt, at_ms } = effects[0] else { panic!("expected a timer") };
        (attempt, at_ms)
    }

    #[test]
    fn actions_hide_and_collapse_follow_upstream() {
        assert!(!has_visible_toast_action(None));
        assert!(!has_visible_toast_action(Some("")));
        assert!(has_visible_toast_action(Some("Undo")));
        assert!(!should_hide_collapsed_toast_content(0, 3));
        assert!(should_hide_collapsed_toast_content(1, 3));
    }

    #[test]
    fn layout_offsets_sum_heights_and_skip_ending_toasts() {
        let layout = build_visible_toast_layout(&[
            input(Some(40.0), false), input(Some(60.0), false), input(Some(30.0), false),
        ]);
        assert_eq!(layout.frontmost_height, 40.0);
        assert_eq!(pairs(&layout), [(0, 0.0), (1, 40.0), (2, 100.0)]);

        // Ending advances the full sequence only; live cards still come first and second.
        let layout = build_visible_toast_layout(&[
            input(Some(40.0), true), input(Some(50.0), false), input(Some(20.0), false),
        ]);
        assert_eq!(layout.frontmost_height, 50.0);
        assert_eq!(pairs(&layout), [(0, 0.0), (0, 0.0), (1, 50.0)]);

        let layout = build_visible_toast_layout(&[
            input(None, false), input(Some(f32::NAN), false), input(Some(-4.0), false), input(Some(0.0), false),
        ]);
        assert_eq!(layout.frontmost_height, 0.0);
        assert!(layout.items.iter().all(|item| item.offset_y == 0.0));
    }

    #[test]
    fn thread_scoped_toasts_show_only_on_their_thread() {
        let active = ToastThreadRef { environment_id: "env-1".into(), thread_id: "t-1".into() };
        let scope = |environment_id: &str, thread_id: &str| ToastScope {
            thread_ref: Some(ToastThreadRef { environment_id: environment_id.into(), thread_id: thread_id.into() }),
            thread_id: None,
        };
        assert!(should_render_thread_scoped_toast(Some(&scope("env-1", "t-1")), Some(&active)));
        assert!(!should_render_thread_scoped_toast(Some(&scope("env-1", "t-2")), Some(&active)));
        assert!(!should_render_thread_scoped_toast(Some(&scope("env-2", "t-1")), Some(&active)));
        assert!(!should_render_thread_scoped_toast(Some(&scope("env-1", "t-1")), None));
        let by_thread = ToastScope { thread_ref: None, thread_id: Some("t-1".into()) };
        assert!(should_render_thread_scoped_toast(Some(&by_thread), Some(&active)));
        assert!(should_render_thread_scoped_toast(Some(&ToastScope::default()), None));
        assert!(should_render_thread_scoped_toast(None, None));
    }

    #[test]
    fn only_long_error_descriptions_clamp() {
        let short = "x".repeat(ERROR_DESCRIPTION_CLAMP_MIN_CHARS - 1);
        let exact = "x".repeat(ERROR_DESCRIPTION_CLAMP_MIN_CHARS);
        assert!(!error_description_clamps(Some(ToastType::Error), Some(&short)));
        assert!(error_description_clamps(Some(ToastType::Error), Some(&exact)));
        assert!(!error_description_clamps(Some(ToastType::Info), Some(&exact)));
        assert!(!error_description_clamps(Some(ToastType::Error), None));
    }

    #[test]
    fn visible_time_counts_down_to_one_close() {
        let mut seq = Seq::default();
        let mut state = VisibleDismiss::Off;
        step_visible_dismiss(&mut seq, &mut state, VisibleDismissEvent::Start { timeout_ms: 5000.0 });
        assert_eq!(state, VisibleDismiss::Paused { remaining_ms: 5000.0 });

        let (attempt, at_ms) = wake(&sync(&mut seq, &mut state, true, 1000.0));
        assert_eq!(at_ms, 6000.0);
        assert_eq!(due(&mut seq, &mut state, attempt, 6000.0), [VisibleDismissEffect::Close]);
        assert_eq!(state, VisibleDismiss::Elapsed);
        // A second due never closes twice.
        assert!(due(&mut seq, &mut state, attempt, 6001.0).is_empty());

        // Zero and non-finite timeouts never enter the machine.
        for timeout_ms in [0.0, -1.0, f64::NAN] {
            let mut state = VisibleDismiss::Paused { remaining_ms: 10.0 };
            step_visible_dismiss(&mut seq, &mut state, VisibleDismissEvent::Start { timeout_ms });
            assert_eq!(state, VisibleDismiss::Off);
            assert!(sync(&mut seq, &mut state, true, 10.0).is_empty());
        }
    }

    #[test]
    fn blurred_time_does_not_count() {
        let mut seq = Seq::default();
        let mut state = VisibleDismiss::Paused { remaining_ms: 5000.0 };
        let (first, _) = wake(&sync(&mut seq, &mut state, true, 0.0));

        // Visible for 2 s, then blurred for a long time; the old timer is stale.
        sync(&mut seq, &mut state, false, 2000.0);
        assert_eq!(state, VisibleDismiss::Paused { remaining_ms: 3000.0 });
        assert!(due(&mut seq, &mut state, first, 20_000.0).is_empty());

        // Focus returns much later; only the remaining 3 s count.
        let (second, at_ms) = wake(&sync(&mut seq, &mut state, true, 30_000.0));
        assert_eq!(at_ms, 33_000.0);
        assert_eq!(due(&mut seq, &mut state, second, 33_000.0), [VisibleDismissEffect::Close]);
    }
}
