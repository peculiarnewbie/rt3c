//! Where the chat column and the thread details card sit on the chat canvas: the area under the
//! chat header that holds the timeline and the composer. Upstream: `chatCanvasLayout.ts`
//! (`resolveChatCanvasLayout`), `threadDetailsCardLayout.ts` (`resolveThreadDetailsCardLayout`)
//! and `canvasStore.ts` (`resolveChatCanvasModel`) at `UPSTREAM`, without the preview mini player
//! and the find bar, which rt3c doesn't have.
//!
//! The shell measures the canvas under [`CANVAS_KEY`]; the shell (to narrow the chat column), the
//! chat header (to pick the toggle's presentation) and the thread details card (to place itself)
//! all derive their geometry from that one size through [`chat_canvas`].

use crate::{AppState, ThreadId};

/// The layout key of the chat canvas. Features read its size with `cx.layout_size(CANVAS_KEY)`.
pub const CANVAS_KEY: &str = "shell/chat-canvas";

/// `THREAD_DETAILS_CARD_GAP` (and `chatCanvasLayout`'s `GAP`).
pub const CARD_GAP: f32 = 12.0;
/// `DETAILS_CARD_CLEARANCE`: room between the chat column and the card.
pub const CARD_CLEARANCE: f32 = 32.0;
/// `--thread-details-panel-width: 17.5rem`.
pub const CARD_WIDTH: f32 = 280.0;
/// The chat lane's inline padding past `sm` (`.chat-content-lane` `sm:ps-12`).
pub const LANE_PADDING: f32 = 48.0;
/// `--chat-content-max-width: 46rem`.
pub const LANE_MAX_WIDTH: f32 = 736.0;
/// The width probe's `min-w-[40rem]`.
pub const LANE_MIN_WIDTH: f32 = 640.0;
/// `resolveThreadDetailsCardLayout` gives up below this height.
const CARD_MIN_HEIGHT: f32 = 160.0;

/// How the thread details card shows (upstream `ThreadPanelPresentation`): `Inline` floats it on
/// the canvas beside a narrowed chat column; `Popover` opens it from the header toggle when the
/// canvas is too narrow for both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThreadPanelPresentation {
    #[default]
    Inline,
    Popover,
}

/// Whether a thread's details card is open in each presentation (upstream
/// `ThreadPanelVisibility`). New threads start with the inline card open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadPanelVisibility {
    pub inline_open: bool,
    pub popover_open: bool,
}

impl Default for ThreadPanelVisibility {
    /// `DEFAULT_THREAD_PANEL_VISIBILITY`.
    fn default() -> Self {
        Self {
            inline_open: true,
            popover_open: false,
        }
    }
}

impl ThreadPanelVisibility {
    pub fn open(self, presentation: ThreadPanelPresentation) -> bool {
        match presentation {
            ThreadPanelPresentation::Inline => self.inline_open,
            ThreadPanelPresentation::Popover => self.popover_open,
        }
    }

    pub fn set(&mut self, presentation: ThreadPanelPresentation, open: bool) {
        match presentation {
            ThreadPanelPresentation::Inline => self.inline_open = open,
            ThreadPanelPresentation::Popover => self.popover_open = open,
        }
    }
}

/// Where the inline card sits, relative to the canvas's top-left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardPlacement {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    /// The card's `max-height`; it is as tall as its content up to this.
    pub max_height: f32,
}

/// The chat column: `left` from the canvas's left edge, and `inset_end`, the extra
/// `--chat-lane-inset-end` padding the lanes add on their right so they centre on the column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChatLane {
    pub left: f32,
    pub width: f32,
    pub inset_end: f32,
}

/// The canvas's geometry for the selected thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChatCanvas {
    pub lane: ChatLane,
    /// `Inline` when the card fits beside a chat column of at least [`LANE_MIN_WIDTH`].
    pub presentation: ThreadPanelPresentation,
    /// The inline card while it is open and fits; `None` hides it.
    pub card: Option<CardPlacement>,
}

/// `resolveThreadDetailsCardLayout` with no preview frame and no find bar: the card's spot at
/// the canvas's top right, or `None` when the chat column would drop below its minimum width or
/// the card below 160 pt.
pub fn card_placement(container: [f32; 2]) -> Option<CardPlacement> {
    let [width, height] = container;
    let x = width - CARD_WIDTH - CARD_GAP;
    if width - CARD_WIDTH - CARD_GAP - CARD_CLEARANCE - LANE_PADDING < LANE_MIN_WIDTH {
        return None;
    }
    let y = CARD_GAP;
    let max_height = height - y - CARD_GAP;
    if max_height < CARD_MIN_HEIGHT {
        return None;
    }
    Some(CardPlacement {
        x,
        y,
        width: CARD_WIDTH,
        max_height,
    })
}

/// `resolveChatCanvasLayout` without a preview: the centred chat column, moved left and
/// narrowed to stay [`CARD_CLEARANCE`] clear of the card's left edge (`card_left`) when one shows.
pub fn chat_lane(container_width: f32, card_left: Option<f32>) -> ChatLane {
    let padding = LANE_PADDING;
    let centered = (container_width - padding * 2.0).min(LANE_MAX_WIDTH).max(0.0);
    let lane_right = card_left.map_or(container_width - padding, |left| left - CARD_CLEARANCE);
    let width = centered.min(lane_right - padding).max(0.0);
    let center_left = (container_width - width) / 2.0;
    let left = center_left.min(lane_right - width).max(padding);
    ChatLane {
        left,
        width,
        inset_end: (container_width - left * 2.0 - width).max(0.0),
    }
}

/// The canvas for `thread` at `container` (`[w, h]`) given its card visibility
/// (`resolveChatCanvasModel`). The card counts against the chat column only while it shows.
pub fn chat_canvas(container: [f32; 2], visibility: ThreadPanelVisibility) -> ChatCanvas {
    let placement = card_placement(container);
    let presentation = if placement.is_some() {
        ThreadPanelPresentation::Inline
    } else {
        ThreadPanelPresentation::Popover
    };
    let card = placement.filter(|_| visibility.inline_open);
    ChatCanvas {
        lane: chat_lane(container[0], card.map(|c| c.x)),
        presentation,
        card,
    }
}

impl AppState {
    /// The selected thread's card visibility (the default for a thread never toggled).
    pub fn thread_panel(&self, thread: &ThreadId) -> ThreadPanelVisibility {
        self.thread_panels.get(thread).copied().unwrap_or_default()
    }

    /// Changes `thread`'s card visibility; a thread back at the default keeps no entry
    /// (`updateThreadPanelVisibilityMap`). For the shell's intent handling, not features.
    pub fn update_thread_panel(
        &mut self,
        thread: &ThreadId,
        f: impl FnOnce(&mut ThreadPanelVisibility),
    ) {
        let mut visibility = self.thread_panel(thread);
        f(&mut visibility);
        if visibility == ThreadPanelVisibility::default() {
            self.thread_panels.remove(thread);
        } else {
            self.thread_panels.insert(thread.clone(), visibility);
        }
    }

    /// [`chat_canvas`] for the selected thread at `container`; with no thread selected, no card.
    pub fn chat_canvas(&self, container: [f32; 2]) -> ChatCanvas {
        let visibility = match self.selected_thread() {
            Some(id) => self.thread_panel(id),
            None => ThreadPanelVisibility {
                inline_open: false,
                popover_open: false,
            },
        };
        chat_canvas(container, visibility)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 1280 × 800 window with the sidebar open: a 1024 × 748 canvas (parity `window`).
    const CANVAS: [f32; 2] = [1024.0, 748.0];

    #[test]
    fn the_card_narrows_and_shifts_the_chat_column() {
        let canvas = chat_canvas(CANVAS, ThreadPanelVisibility::default());
        assert_eq!(canvas.presentation, ThreadPanelPresentation::Inline);
        let card = canvas.card.expect("the card fits");
        assert_eq!((card.x, card.y, card.width), (732.0, 12.0, 280.0));
        assert_eq!(card.max_height, 724.0);
        assert_eq!(
            canvas.lane,
            ChatLane {
                left: 48.0,
                width: 652.0,
                inset_end: 276.0
            }
        );
    }

    #[test]
    fn a_closed_card_leaves_the_column_centred() {
        let hidden = ThreadPanelVisibility {
            inline_open: false,
            popover_open: false,
        };
        let canvas = chat_canvas(CANVAS, hidden);
        assert_eq!(canvas.card, None);
        assert_eq!(canvas.presentation, ThreadPanelPresentation::Inline);
        assert_eq!(
            canvas.lane,
            ChatLane {
                left: 144.0,
                width: 736.0,
                inset_end: 0.0
            }
        );
    }

    #[test]
    fn a_narrow_canvas_turns_the_card_into_a_popover() {
        // 280 + 12 + 32 + 48 + 640 = 1012 is the narrowest canvas that keeps the card inline.
        assert!(card_placement([1012.0, 748.0]).is_some());
        let canvas = chat_canvas([1011.0, 748.0], ThreadPanelVisibility::default());
        assert_eq!(canvas.presentation, ThreadPanelPresentation::Popover);
        assert_eq!(canvas.card, None);
        assert_eq!(canvas.lane.width, 736.0);
        // Too short for the card's 160 pt minimum.
        assert!(card_placement([1024.0, 183.0]).is_none());
    }
}
