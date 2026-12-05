//! The thread details card: a floating card at the chat canvas's top right that shows where the
//! open thread runs (environment, editor, project scripts) and its version control (branch, git
//! action, changes). Upstream: `apps/web/src/components/chat/ThreadDetailsPanel.tsx`,
//! `ThreadDetailsCard.tsx`, `ThreadDetailsBlocks.tsx`, `ThreadDetailsSection.tsx` and
//! `threadDetailsCardLayout.ts` at `UPSTREAM`.
//!
//! Inline (the default) the card floats at the canvas's top right and the shell narrows the chat
//! column beside it (`t3_kernel::canvas`). On a canvas too narrow for both (the right panel open,
//! a small window) it becomes a popover that the chat header's toggle opens over the chat.
//!
//! Shows the default items in the default order (`threadDetailsItems.ts` with no saved
//! settings); the items menu, block dragging and the compact and essential densities are not
//! ported. Every row's menu (editor, script actions, branch picker, git options) is inert.

mod blocks;
mod rows;
mod scenes;

use rune::{Cx, El, ScrollSpec, Tx, col, el};
use t3_kernel::canvas::{CANVAS_KEY, CARD_GAP};
use t3_kernel::{
    AppState, BlockGroup, DetailsSettings, Feature, Intent, Region, ThreadPanelPresentation,
    View, details_block, is_visible, resolve_order, resolve_visibility,
};
use t3_ui::palette;

use blocks::Ctx;

pub const FEATURES: &[Feature] = &[Feature {
    id: "thread-details",
    region: Region::ChatOverlay,
    order: 0,
    view,
}];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    // The open thread with the card inline, as a new user first sees it (parity `window`).
    ("thread-details-default", |_| {}),
    ("thread-details-light", |s| s.dark = false),
    // The header toggle closed the card: the chat column centres again.
    ("thread-details-hidden", scenes::hidden),
    // The right panel open leaves no room: the toggle opens the card as a popover.
    ("thread-details-popover", scenes::popover),
    // A worktree thread with a script, local changes and a pushed branch.
    ("thread-details-busy", scenes::busy),
    // A folder that is not a repository: no branch, Initialize Git.
    ("thread-details-not-repo", scenes::not_repo),
];

fn view(s: &AppState, cx: &mut Cx<AppState>) -> Option<View> {
    let id = s.selected_thread()?;
    let size = cx.layout_size(CANVAS_KEY)?;
    let canvas = s.chat_canvas(size);
    let p = palette(s.dark);
    if let Some(place) = canvas.card {
        let card = card(s, &p)?
            .max_h(place.max_height)
            .pin(None, Some(place.y), Some(CARD_GAP), None)
            .w(place.width);
        return Some(card);
    }
    if canvas.presentation == ThreadPanelPresentation::Popover
        && s.thread_panel(id).popover_open
    {
        // The popover opens under the header toggle, at the canvas's top right; a press outside
        // it or Escape closes it.
        let close = {
            let thread = id.clone();
            move |s: &mut AppState, _tx: &mut Tx| {
                s.send(Intent::SetThreadPanelOpen {
                    thread: thread.clone(),
                    presentation: ThreadPanelPresentation::Popover,
                    open: false,
                })
            }
        };
        let width = t3_kernel::canvas::CARD_WIDTH.min(size[0] - CARD_GAP * 2.0);
        let card = card(s, &p)?
            .role("dialog")
            .w(width)
            .max_h((size[1] - CARD_GAP * 2.0).max(0.0))
            .pin(None, Some(CARD_GAP), Some(CARD_GAP), None)
            .modal_tx(true, close.clone())
            .on_escape(close);
        return Some(card);
    }
    None
}

/// The card (`dropdown-glass rounded-2xl` around a scroll area) with the default blocks.
fn card(s: &AppState, p: &t3_ui::Palette) -> Option<El> {
    let thread = s.model.thread(s.selected_thread()?)?;
    let ctx = Ctx {
        s,
        p,
        thread,
        project: s.model.project(&thread.project),
    };
    let settings = DetailsSettings::default();
    let visible = resolve_visibility(&settings);
    // Item visibility per block (`show` in `ThreadDetailsPanel`): the git block shows for Git
    // actions or Changes, the relationships block for Lineage or Side chats.
    let shown = |block: &str| match block {
        "git" | "repositories" => {
            is_visible(&visible, "gitActions") || is_visible(&visible, "changes")
        }
        "relationships" => is_visible(&visible, "lineage") || is_visible(&visible, "sideChats"),
        id => is_visible(&visible, id),
    };

    // Neighbours of one group share a section (`ThreadDetailsBlocks`' runs).
    let mut units: Vec<(Option<BlockGroup>, Vec<El>)> = Vec::new();
    for id in resolve_order(&settings) {
        if !shown(id) {
            continue;
        }
        let Some(rows) = blocks::block(&ctx, id) else {
            continue;
        };
        let group = details_block(id).and_then(|b| b.group);
        match units.last_mut() {
            Some((Some(last), unit)) if Some(*last) == group => unit.extend(rows),
            _ => units.push((group, rows)),
        }
    }

    let mut content = col().key("thread-details/content").w_full();
    for (index, (group, rows)) in units.into_iter().enumerate() {
        if index > 0 {
            // A divider follows only a unit with content (`border-border/65`).
            // TODO(t3-ui): `border-border/65` over the glass card; `card_edge` is the closest.
            content = content.child(
                el().key(format!("thread-details/divider-{index}"))
                    .w_full()
                    .h(1.0)
                    .fill(p.card_edge),
            );
        }
        // `ThreadDetailsSection`: `px-2 pt-2 pb-2.5`. An ungrouped block brings its own.
        let mut unit = col()
            .key(format!("thread-details/unit-{index}"))
            .w_full()
            .px(8.0)
            .pt(8.0)
            .pb(10.0);
        if group.is_none() {
            unit = col().key(format!("thread-details/unit-{index}")).w_full();
        }
        for r in rows {
            unit = unit.child(r);
        }
        content = content.child(unit);
    }

    Some(
        col()
            .key("thread-details")
            .role("complementary")
            .label("Thread details")
            .radius(16.0)
            .fill(p.dropdown_glass)
            // `dropdown-glass`: `1px solid color-mix(var(--contrast-foreground) 10%)`.
            // TODO(t3-ui): the glass rim; `card_border` is the closest flattened token.
            .border(1.0, p.card_border)
            .border_layout()
            .clip_rounded(16.0)
            .child(
                col()
                    .key("thread-details/scroll")
                    .w_full()
                    .shrink()
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(content),
            ),
    )
}
