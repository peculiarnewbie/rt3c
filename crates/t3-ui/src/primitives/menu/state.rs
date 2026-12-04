//! Ported from upstream `apps/web/src/components/ui/menu.tsx` (T3 Code 23edd5bf83), the Base UI
//! `Menu` it wraps, and the WAI-ARIA menu keyboard model: the highlight walk over a menu's
//! entries.
//!
//! Upstream opens with the first enabled row highlighted, ArrowDown/ArrowUp (and the horizontal
//! arrows in a submenu) visit only enabled items (separators and group labels are not focusable),
//! the walk wraps at the ends, Return or Space presses the highlighted row, and Escape dismisses
//! the popup. Rune's `focus_group` carries these rules out in the live popup; [`Keyboard`] is
//! the same behaviour as a [`rune::machine`], so the tests can pin every transition without a
//! window and a popup that keeps its highlight in app state can reuse it.

use rune::machine::Effects;

/// One entry the keyboard walks over: an item, a separator or a group label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// A menu row. A disabled row is skipped by the arrows and cannot be pressed.
    Item { disabled: bool },
    /// A separator: visible, never highlighted.
    Separator,
    /// A group label: visible, never highlighted.
    Label,
}

impl Row {
    fn focusable(self) -> bool {
        matches!(self, Row::Item { disabled: false })
    }
}

/// The menu's keyboard phase. `highlighted` indexes [`Keyboard`]'s rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// The popup is not open; arrows do nothing.
    #[default]
    Closed,
    /// The popup is open. `highlighted` is `None` only when no row can be highlighted.
    Open { highlighted: Option<usize> },
}

/// A key or lifecycle event the keyboard reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The popup mounted: highlight the first enabled row, as Base UI does.
    Open,
    /// ArrowDown, or ArrowRight in a submenu: the next enabled row, wrapping.
    Down,
    /// ArrowUp, or ArrowLeft in a submenu: the previous enabled row, wrapping.
    Up,
    /// Return or Space: press the highlighted row.
    Enter,
    /// Escape: dismiss the popup.
    Escape,
    /// The caller closed the popup for another reason.
    Close,
}

/// What the caller carries out after a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Move the highlight (and focus) to this entry index.
    Highlight(usize),
    /// Press this entry, as a pointer press would.
    Activate(usize),
    /// Dismiss the popup.
    Close,
}

/// The highlight walk over one menu's entries.
#[derive(Clone, Debug, Default)]
pub struct Keyboard {
    rows: Vec<Row>,
    state: State,
}

impl Keyboard {
    /// A keyboard machine for a menu whose entries are `rows`.
    pub fn new(rows: impl IntoIterator<Item = Row>) -> Self {
        Keyboard { rows: rows.into_iter().collect(), state: State::Closed }
    }

    /// The current phase.
    pub fn state(&self) -> State {
        self.state
    }

    /// Feeds one event and returns what the caller should do.
    pub fn step(&mut self, event: Event) -> Effects<Effect> {
        match (self.state, event) {
            (_, Event::Close) => {
                self.state = State::Closed;
                Effects::none()
            }
            (_, Event::Escape) => {
                self.state = State::Closed;
                Effects::one(Effect::Close)
            }
            (State::Closed, Event::Open) => {
                let highlighted = self.first();
                self.state = State::Open { highlighted };
                highlighted.map_or_else(Effects::none, |i| Effects::one(Effect::Highlight(i)))
            }
            (State::Open { .. }, Event::Open) | (State::Closed, _) => Effects::none(),
            (State::Open { highlighted }, Event::Down) => {
                let next = highlighted.and_then(|i| self.after(i)).or_else(|| self.first());
                self.highlight(next)
            }
            (State::Open { highlighted }, Event::Up) => {
                let next = highlighted.and_then(|i| self.before(i)).or_else(|| self.last());
                self.highlight(next)
            }
            (State::Open { highlighted: Some(i) }, Event::Enter) => {
                if self.rows.get(i).is_some_and(|row| row.focusable()) {
                    Effects::one(Effect::Activate(i))
                } else {
                    Effects::none()
                }
            }
            (State::Open { highlighted: None }, Event::Enter) => Effects::none(),
        }
    }

    fn highlight(&mut self, next: Option<usize>) -> Effects<Effect> {
        let State::Open { highlighted } = &mut self.state else { return Effects::none() };
        let changed = *highlighted != next;
        *highlighted = next;
        match (changed, next) {
            (true, Some(i)) => Effects::one(Effect::Highlight(i)),
            _ => Effects::none(),
        }
    }

    fn first(&self) -> Option<usize> {
        (0..self.rows.len()).find(|&i| self.rows[i].focusable())
    }

    fn last(&self) -> Option<usize> {
        (0..self.rows.len()).rev().find(|&i| self.rows[i].focusable())
    }

    fn after(&self, from: usize) -> Option<usize> {
        self.walk(from, true)
    }

    fn before(&self, from: usize) -> Option<usize> {
        self.walk(from, false)
    }

    /// The next enabled row from `from`, wrapping; `from` itself is reached after a full turn.
    fn walk(&self, from: usize, forward: bool) -> Option<usize> {
        let len = self.rows.len();
        (1..=len).map(|step| {
            if forward { (from + step) % len } else { (from + len - step) % len }
        }).find(|&i| self.rows[i].focusable())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `First`, a disabled row, a separator, `Third`, a label, `Last`.
    fn rows() -> Vec<Row> {
        vec![
            Row::Item { disabled: false },
            Row::Item { disabled: true },
            Row::Separator,
            Row::Item { disabled: false },
            Row::Label,
            Row::Item { disabled: false },
        ]
    }

    fn effects(effects: Effects<Effect>) -> Vec<Effect> {
        effects.into_iter().collect()
    }

    #[test]
    fn opening_highlights_the_first_enabled_row() {
        let mut k = Keyboard::new(rows());
        assert_eq!(effects(k.step(Event::Open)), vec![Effect::Highlight(0)]);
        assert_eq!(k.state(), State::Open { highlighted: Some(0) });
        assert!(effects(k.step(Event::Open)).is_empty(), "opening twice changes nothing");
    }

    #[test]
    fn a_disabled_first_row_is_skipped_when_opening() {
        let rows = [
            Row::Separator,
            Row::Item { disabled: true },
            Row::Label,
            Row::Item { disabled: false },
        ];
        let mut k = Keyboard::new(rows);
        assert_eq!(effects(k.step(Event::Open)), vec![Effect::Highlight(3)]);
    }

    #[test]
    fn arrows_move_the_highlight_and_skip_disabled_rows_and_separators() {
        let mut k = Keyboard::new(rows());
        k.step(Event::Open);

        // Down walks First -> Third -> Last, stepping over the disabled row and the separators.
        assert_eq!(effects(k.step(Event::Down)), vec![Effect::Highlight(3)]);
        assert_eq!(effects(k.step(Event::Down)), vec![Effect::Highlight(5)]);
        // Down at the end wraps to the start.
        assert_eq!(effects(k.step(Event::Down)), vec![Effect::Highlight(0)]);
        // Up at the start wraps to the end.
        assert_eq!(effects(k.step(Event::Up)), vec![Effect::Highlight(5)]);
        assert_eq!(effects(k.step(Event::Up)), vec![Effect::Highlight(3)]);
        assert_eq!(effects(k.step(Event::Up)), vec![Effect::Highlight(0)]);
        assert_eq!(k.state(), State::Open { highlighted: Some(0) });
    }

    #[test]
    fn enter_activates_the_highlighted_row() {
        let mut k = Keyboard::new(rows());
        k.step(Event::Open);
        k.step(Event::Down);
        assert_eq!(effects(k.step(Event::Enter)), vec![Effect::Activate(3)]);
        assert_eq!(k.state(), State::Open { highlighted: Some(3) });
    }

    #[test]
    fn escape_closes_the_menu_and_disarms_the_arrows() {
        let mut k = Keyboard::new(rows());
        k.step(Event::Open);
        assert_eq!(effects(k.step(Event::Escape)), vec![Effect::Close]);
        assert_eq!(k.state(), State::Closed);
        assert!(effects(k.step(Event::Down)).is_empty(), "a closed menu ignores the arrows");
    }

    #[test]
    fn a_menu_without_enabled_rows_opens_without_a_highlight() {
        let rows = [Row::Separator, Row::Item { disabled: true }];
        let mut k = Keyboard::new(rows);
        assert!(effects(k.step(Event::Open)).is_empty());
        assert_eq!(k.state(), State::Open { highlighted: None });
        assert!(effects(k.step(Event::Down)).is_empty());
        assert!(effects(k.step(Event::Enter)).is_empty());
    }
}
