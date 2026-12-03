//! Ported from upstream `apps/web/src/components/ui/tooltip.tsx` and
//! `apps/web/src/components/ui/shared-tooltip.tsx` (T3 Code 23edd5bf83).
//!
//! A tooltip is a popover-surface card with a label, anchored 4 points from its trigger:
//! `rounded-md border bg-popover text-popover-foreground text-xs`, the label inset `px-2 py-1`
//! (`text-xs/leading-snug`, `max-w-80`; the `code` variant swaps in `font-mono text-[11px]
//! leading-relaxed max-w-120`). The `glass` variant is the hover-card surface: popover at 84%
//! over a 12 point backdrop blur, with a 10% foreground rim and `shadow-xl`.
//!
//! The timing is Base UI's, restated by `shared-tooltip.tsx`: open 600 ms after the pointer
//! rests on a trigger, open at once if another tooltip closed within the last 400 ms, and stay
//! open for a 100 ms grace after the pointer leaves so it can travel into a hoverable popup.
//! [`Hover`] is that behaviour as a [`rune::machine`] state machine; it returns the deadline to
//! wake at, and the caller turns a due [`Effect::WakeAt`] back into [`Event::Wake`].
//!
//! Left to Rune's overlay runtime: Base UI's positioner keeps a popup 5 points inside the
//! window and below the native titlebar (Rune keeps 8 and knows no titlebar), freezes a closing
//! popup where it opened (Rune re-anchors it), and slides between unlike placements when one
//! shared tooltip moves triggers (Rune jumps). A scroll area dismisses its tooltips through
//! [`Event::Release`].

use rune::machine::{Attempt, Effects, Seq};
use rune::{Align, Color, El, Shadow, Side, Transition, Vec2, col, row, text};

use crate::{Palette, type_scale};

/// `OPEN_DELAY_MS` in `shared-tooltip.tsx`: a rest before the tooltip opens.
pub const OPEN_DELAY: f64 = 0.6;
/// `REOPEN_WINDOW_MS`: moving to the next trigger right after a close opens at once.
pub const REOPEN_WINDOW: f64 = 0.4;
/// `CLOSE_GRACE_MS`: time to travel from the trigger into a hoverable popup.
pub const CLOSE_GRACE: f64 = 0.1;
/// `TooltipPopup`'s default `sideOffset`.
pub const SIDE_OFFSET: f32 = 4.0;

/// `TooltipPopup`'s `variant` prop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TooltipVariant {
    /// `border bg-popover shadow-md/5`.
    #[default]
    Default,
    /// `dropdown-glass shadow-xl shadow-black/25`, used by hover cards.
    Glass,
    /// A path or snippet: `font-mono text-[11px] leading-relaxed max-w-120`.
    Code,
}

/// `text-xs leading-snug`: 12 points on a 16.5 point line.
const LABEL: rune::TextStyle = type_scale::XS.lh(16.5);
/// `text-[11px] leading-relaxed`, in the app's monospace family.
// TODO(t3-ui): a mono caption token for `text-[11px] leading-relaxed`.
const CODE: rune::TextStyle = rune::TextStyle::new(11.0, 400.0).lh(17.875).mono();

// ---------------------------------------------------------------------------------------------
// Timing (`shared-tooltip.tsx`)

/// What a tooltip is doing. Only the phase that is running carries data: a pending or closing
/// timer keeps its fencing [`Attempt`] and deadline, and idle remembers when the last tooltip
/// closed so the next one can skip the delay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// Nothing shows. `last_closed` arms the 400 ms reopen window.
    Idle { last_closed: Option<f64> },
    /// The pointer rests on a trigger; the tooltip opens when the timer comes due.
    Waiting { attempt: Attempt, due: f64 },
    /// The popup shows.
    Open,
    /// The pointer left and the popup is still up for its 100 ms grace.
    Closing { attempt: Attempt, due: f64 },
}

impl Default for State {
    fn default() -> Self {
        State::Idle { last_closed: None }
    }
}

impl State {
    /// Whether the popup is on screen. A closing tooltip stays up through its grace period.
    pub fn shows(&self) -> bool {
        matches!(self, State::Open | State::Closing { .. })
    }
}

/// Something the trigger, the popup or the clock reports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The pointer entered the trigger (`onMouseEnter`).
    Hover { now: f64 },
    /// The pointer left the trigger (`onMouseLeave`).
    Leave { now: f64 },
    /// The pointer entered the popup, holding it open.
    EnterPopup,
    /// Keyboard focus reached the trigger (`:focus-visible` opens with no delay).
    Focus { now: f64 },
    /// Focus left the trigger.
    Blur { now: f64 },
    /// A press dismisses at once, as Base UI's `closeOnClick`.
    Press,
    /// The trigger unmounted, became disabled, or its scroll area scrolled: close at once and
    /// drop a pending open. Upstream's `TooltipScrollDismissArea` does the scroll case.
    Release,
    /// A [`Effect::WakeAt`] deadline came due; stale attempts change nothing.
    Wake { attempt: Attempt, now: f64 },
}

/// What the caller has to do after a step. Timers are carried out by the caller with
/// `tx.wake_at`, matching `rune::machine`'s contract.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// Wake at `due` and step [`Event::Wake`] with `attempt`. A later step invalidates it.
    WakeAt { attempt: Attempt, due: f64 },
}

/// One tooltip's hover timing: the state, plus the sequence that fences its timers.
#[derive(Clone, Debug, Default)]
pub struct Hover {
    seq: Seq,
    state: State,
}

impl Hover {
    /// The current phase.
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Whether the popup should be drawn.
    pub fn shows(&self) -> bool {
        self.state.shows()
    }

    /// Feeds one event and returns the timers the caller should arm.
    pub fn step(&mut self, event: Event) -> Effects<Effect> {
        let state = &mut self.state;
        match (&*state, event) {
            // A press dismisses at once and disarms the reopen window, as `dismiss` does.
            (_, Event::Press) | (_, Event::Release) => {
                *state = State::Idle { last_closed: None };
                Effects::none()
            }
            // Keyboard focus opens with no delay.
            (_, Event::Focus { .. }) => {
                *state = State::Open;
                Effects::none()
            }
            (State::Idle { last_closed }, Event::Hover { now }) => {
                let reopen = last_closed.is_some_and(|closed| now - closed < REOPEN_WINDOW);
                if reopen {
                    *state = State::Open;
                    Effects::none()
                } else {
                    self.wait(now)
                }
            }
            // Moving between triggers, or into the popup, keeps an open tooltip open.
            (State::Closing { .. }, Event::Hover { .. })
            | (State::Closing { .. }, Event::EnterPopup) => {
                *state = State::Open;
                Effects::none()
            }
            (State::Open, Event::Hover { .. })
            | (State::Open, Event::EnterPopup)
            | (State::Waiting { .. }, Event::Hover { .. })
            | (State::Idle { .. }, Event::EnterPopup) => Effects::none(),
            (State::Open, Event::Leave { now }) | (State::Open, Event::Blur { now }) => {
                self.close(now)
            }
            (State::Idle { .. }, Event::Leave { .. })
            | (State::Waiting { .. }, Event::Leave { .. })
            | (State::Idle { .. }, Event::Blur { .. })
            | (State::Waiting { .. }, Event::Blur { .. }) => {
                *state = State::Idle { last_closed: None };
                Effects::none()
            }
            // Leaving the popup during the grace restarts it, as `hide` reschedules its timer.
            (State::Closing { .. }, Event::Leave { now })
            | (State::Closing { .. }, Event::Blur { now }) => self.close(now),
            (State::Waiting { attempt, due }, Event::Wake { attempt: a, now })
                if *attempt == a && now >= *due =>
            {
                *state = State::Open;
                Effects::none()
            }
            (State::Closing { attempt, due }, Event::Wake { attempt: a, now })
                if *attempt == a && now >= *due =>
            {
                *state = State::Idle { last_closed: Some(now) };
                Effects::none()
            }
            _ => Effects::none(),
        }
    }

    fn wait(&mut self, now: f64) -> Effects<Effect> {
        let attempt = self.seq.next();
        let due = now + OPEN_DELAY;
        self.state = State::Waiting { attempt, due };
        Effects::one(Effect::WakeAt { attempt, due })
    }

    fn close(&mut self, now: f64) -> Effects<Effect> {
        let attempt = self.seq.next();
        let due = now + CLOSE_GRACE;
        self.state = State::Closing { attempt, due };
        Effects::one(Effect::WakeAt { attempt, due })
    }
}

// ---------------------------------------------------------------------------------------------
// Surface (`tooltip.tsx`)

/// `rounded-md` (`--radius-md` is `--radius` 8 minus 2).
const RADIUS: f32 = 6.0;
/// `max-w-80`.
const MAX_W: f32 = 320.0;
/// `max-w-120`.
const CODE_MAX_W: f32 = 480.0;
/// `glass-opacity` is 80%: `color-mix(in srgb, popover 18%, popover@80%)` is popover at 83.6%.
const GLASS_ALPHA: f32 = 0.836;

/// The tooltip surface with a plain `label` in `variant`'s type. It draws in flow;
/// [`anchored_tooltip`] places it against a trigger.
pub fn tooltip(p: &Palette, label: impl Into<String>, variant: TooltipVariant) -> El {
    let label = label.into();
    tooltip_content(p, label_text(p, &label, variant), variant).label(label)
}

/// The tooltip surface around arbitrary `content`, upstream's `children`: a label with a
/// keyboard hint, or a hover card's rows. Style the content's own text; [`tooltip`] is the
/// plain-label shorthand.
pub fn tooltip_content(p: &Palette, content: El, variant: TooltipVariant) -> El {
    let card = row()
        .w_fit()
        .max_w(max_width(variant))
        .radius(RADIUS)
        .px(8.0)
        .py(4.0)
        .border_layout()
        .role("tooltip")
        .child(content.shrink());
    match variant {
        TooltipVariant::Default => {
            // `shadow-md/5`: the elevation token at 5% opacity, almost only a hairline.
            let elevation = Color::BLACK.alpha(0.005);
            // `before:shadow-[0_1px_black/4%]` in light, `0 -1px white/6%` in dark: a 1 point
            // top-lit or bottom-shadowed rim on the popup's inner layer.
            let rim = if dark(p) {
                Shadow { y: -1.0, color: Color::WHITE.alpha(0.06), ..Shadow::default() }
            } else {
                Shadow { y: 1.0, color: Color::BLACK.alpha(0.04), ..Shadow::default() }
            };
            card.fill(p.popover)
                .border(1.0, p.border)
                .box_shadow(Shadow {
                    y: 4.0,
                    blur: 6.0,
                    spread: -1.0,
                    color: elevation,
                    ..Shadow::default()
                })
                .box_shadow(Shadow {
                    y: 2.0,
                    blur: 4.0,
                    spread: -2.0,
                    color: elevation,
                    ..Shadow::default()
                })
                .box_shadow(rim)
        }
        TooltipVariant::Glass => card
            .fill(p.popover.alpha(GLASS_ALPHA))
            // `--glass-blur` is 12 points, 16 in dark. Rune's backdrop blur has no
            // `--glass-saturation` (1.14 light, 1.08 dark).
            .backdrop_blur(if dark(p) { 16.0 } else { 12.0 })
            .border(1.0, p.fg.alpha(0.10))
            // `shadow-xl shadow-black/25`.
            .box_shadow(Shadow {
                y: 20.0,
                blur: 25.0,
                spread: -5.0,
                color: Color::BLACK.alpha(0.25),
                ..Shadow::default()
            })
            .box_shadow(Shadow {
                y: 8.0,
                blur: 10.0,
                spread: -6.0,
                color: Color::BLACK.alpha(0.25),
                ..Shadow::default()
            }),
        TooltipVariant::Code => card.fill(p.popover).border(1.0, p.border),
    }
}

/// The tooltip surface anchored `side` of the element keyed `anchor` and aligned along it,
/// [`SIDE_OFFSET`] away. It flips to the opposite side and clamps inside the window when it
/// does not fit, and fades in from 98% toward the trigger (`data-starting-style:scale-98`).
pub fn anchored_tooltip(
    p: &Palette,
    anchor: impl Into<String>,
    side: Side,
    align: Align,
    label: impl Into<String>,
    variant: TooltipVariant,
) -> El {
    let label = label.into();
    anchored_tooltip_content(p, anchor, side, align, label_text(p, &label, variant), variant)
        .label(label)
}

/// [`anchored_tooltip`] around arbitrary `content`; set the accessible name yourself.
pub fn anchored_tooltip_content(
    p: &Palette,
    anchor: impl Into<String>,
    side: Side,
    align: Align,
    content: El,
    variant: TooltipVariant,
) -> El {
    let anchor = anchor.into();
    tooltip_content(p, content, variant)
        .key(format!("{anchor}/tooltip"))
        .anchored_fit(anchor, side, align, SIDE_OFFSET)
        .transition(Transition::scale_anchor(0.98, origin(side, align)))
}

/// The label text in `variant`'s type; `wrap_anywhere` and the card's shrink make it fit.
fn label_text(p: &Palette, label: &str, variant: TooltipVariant) -> El {
    let style = match variant {
        TooltipVariant::Code => CODE,
        TooltipVariant::Default | TooltipVariant::Glass => LABEL,
    };
    text(label).font(style).color(p.fg).wrap_anywhere()
}

/// `max-w-80`, or `max-w-120` for code.
fn max_width(variant: TooltipVariant) -> f32 {
    match variant {
        TooltipVariant::Code => CODE_MAX_W,
        TooltipVariant::Default | TooltipVariant::Glass => MAX_W,
    }
}

/// Where a popup grows from, as the positioner's `--transform-origin`: the trigger-side edge.
fn origin(side: Side, align: Align) -> Vec2 {
    let along = match align {
        Align::Start => 0.0,
        Align::Center => 0.5,
        Align::End => 1.0,
    };
    match side {
        Side::Top => Vec2::new(along, 1.0),
        Side::Bottom => Vec2::new(along, 0.0),
        Side::Left => Vec2::new(1.0, along),
        Side::Right => Vec2::new(0.0, along),
    }
}

/// The palette names no theme, so read it off the foreground's OKLab lightness: a light
/// foreground is the dark theme. The two shadow choices are `tooltip.tsx`'s `dark:before:`.
fn dark(p: &Palette) -> bool {
    p.fg.to_oklab()[0] > 0.5
}

/// Every variant and the placement rules, shown statically open.
pub fn story(p: &Palette) -> El {
    // The three surfaces side by side: a normal label, a hover-card glass surface, and a path.
    let surfaces = row()
        .gap(12.0)
        .center_y()
        .child(tooltip(p, "Save changes", TooltipVariant::Default))
        .child(tooltip(p, "Thread details", TooltipVariant::Glass))
        .child(tooltip(
            p,
            "crates/t3-ui/src/primitives/tooltip.rs",
            TooltipVariant::Code,
        ));

    // Long text wraps at `max-w-80`.
    let wrapped = tooltip(
        p,
        "Open the command palette to search files, threads, and settings.",
        TooltipVariant::Default,
    );

    // Anchoring: each trigger shows its tooltip 4 points above it. The trigger at the far
    // right asks for a right-side tooltip that cannot fit, so it flips left at the window edge.
    let top_trigger = crate::primitives::button(p, "Top", crate::primitives::ButtonVariant::Ghost)
        .key("gallery/tooltip-top")
        .description("Anchored above its trigger");
    let side_trigger = crate::primitives::button(p, "Edge", crate::primitives::ButtonVariant::Ghost)
        .key("gallery/tooltip-edge")
        .description("Flips at the window edge");
    let anchored = row()
        .w_full()
        .h(72.0)
        .center_y()
        .justify_between()
        .child(col().w(220.0).center().child(top_trigger))
        .child(col().w(120.0).center().child(side_trigger))
        .child(anchored_tooltip(
            p,
            "gallery/tooltip-top",
            Side::Top,
            Align::Center,
            "Anchored above its trigger",
            TooltipVariant::Default,
        ))
        .child(anchored_tooltip(
            p,
            "gallery/tooltip-edge",
            Side::Right,
            Align::Center,
            "Flips at the window edge",
            TooltipVariant::Default,
        ));

    col().gap(20.0).child(surfaces).child(wrapped).child(anchored)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wake(effects: Effects<Effect>) -> (Attempt, f64) {
        match effects.into_iter().next() {
            Some(Effect::WakeAt { attempt, due }) => (attempt, due),
            None => panic!("expected a timer"),
        }
    }

    #[test]
    fn opens_after_a_rest() {
        let mut h = Hover::default();
        let (attempt, due) = wake(h.step(Event::Hover { now: 1.0 }));
        assert_eq!(due, 1.0 + OPEN_DELAY);
        assert_eq!(h.state(), &State::Waiting { attempt, due });
        assert!(!h.shows());

        // A stale timer changes nothing.
        h.step(Event::Wake { attempt: Attempt(attempt.0.wrapping_add(1)), now: due });
        assert!(!h.shows());
        // Early wakes change nothing.
        h.step(Event::Wake { attempt, now: due - 0.01 });
        assert!(!h.shows());

        h.step(Event::Wake { attempt, now: due });
        assert_eq!(h.state(), &State::Open);
        assert!(h.shows());
    }

    #[test]
    fn leaving_cancels_a_pending_open() {
        let mut h = Hover::default();
        let (attempt, due) = wake(h.step(Event::Hover { now: 0.0 }));
        h.step(Event::Leave { now: 0.1 });
        assert_eq!(h.state(), &State::Idle { last_closed: None });
        h.step(Event::Wake { attempt, now: due });
        assert!(!h.shows());
    }

    #[test]
    fn reopening_right_after_a_close_skips_the_rest() {
        let mut h = Hover::default();
        h.step(Event::Focus { now: 0.0 });
        // Leaving starts the 100 ms grace; the close lands when the timer comes due.
        let (attempt, due) = wake(h.step(Event::Leave { now: 1.0 }));
        assert_eq!(due, 1.0 + CLOSE_GRACE);
        assert!(h.shows(), "the popup stays up during the grace period");
        h.step(Event::Wake { attempt, now: due });
        assert_eq!(h.state(), &State::Idle { last_closed: Some(due) });

        // Within 400 ms of the close the next hover opens at once.
        assert!(h.step(Event::Hover { now: due + 0.3 }).is_empty());
        assert_eq!(h.state(), &State::Open);

        // After the window it waits again.
        let mut h = Hover::default();
        h.step(Event::Focus { now: 0.0 });
        let (attempt, due) = wake(h.step(Event::Leave { now: 1.0 }));
        h.step(Event::Wake { attempt, now: due });
        assert!(!h
            .step(Event::Hover { now: due + REOPEN_WINDOW + 0.001 })
            .is_empty());
        assert!(!h.shows());
    }

    #[test]
    fn moving_into_the_popup_holds_it_open() {
        let mut h = Hover::default();
        h.step(Event::Focus { now: 0.0 });
        let (attempt, _) = wake(h.step(Event::Leave { now: 1.0 }));
        h.step(Event::EnterPopup);
        assert_eq!(h.state(), &State::Open);
        // The cancelled close timer is stale.
        h.step(Event::Wake { attempt, now: 1.5 });
        assert!(h.shows());
    }

    #[test]
    fn a_press_closes_at_once_and_disarms_reopening() {
        let mut h = Hover::default();
        h.step(Event::Focus { now: 0.0 });
        h.step(Event::Press);
        assert_eq!(h.state(), &State::Idle { last_closed: None });
        assert!(!h.shows());
        // The next hover waits the full rest.
        assert!(!h.step(Event::Hover { now: 0.1 }).is_empty());
    }

    #[test]
    fn leaving_again_during_the_grace_restarts_it() {
        let mut h = Hover::default();
        h.step(Event::Focus { now: 0.0 });
        let (first, _) = wake(h.step(Event::Leave { now: 1.0 }));
        let (second, due) = wake(h.step(Event::Leave { now: 1.05 }));
        assert_ne!(first, second);
        assert!((due - 1.15).abs() < 1e-9);
        // The first timer is stale now.
        h.step(Event::Wake { attempt: first, now: 1.2 });
        assert!(h.shows());
        h.step(Event::Wake { attempt: second, now: due });
        assert!(!h.shows());
    }

    #[test]
    fn blur_closes_after_the_grace() {
        let mut h = Hover::default();
        h.step(Event::Focus { now: 0.0 });
        let (attempt, due) = wake(h.step(Event::Blur { now: 2.0 }));
        assert_eq!(due, 2.0 + CLOSE_GRACE);
        assert!(h.shows());
        h.step(Event::Wake { attempt, now: due });
        assert!(!h.shows());
    }

    #[test]
    fn hover_while_open_keeps_it_open() {
        let mut h = Hover::default();
        h.step(Event::Focus { now: 0.0 });
        assert!(h.step(Event::Hover { now: 5.0 }).is_empty());
        assert_eq!(h.state(), &State::Open);
        // Moving to another trigger does not restart the close grace.
        let (attempt, due) = wake(h.step(Event::Leave { now: 5.0 }));
        assert_eq!(due, 5.0 + CLOSE_GRACE);
        h.step(Event::Wake { attempt, now: due });
        assert!(!h.shows());
    }
}
