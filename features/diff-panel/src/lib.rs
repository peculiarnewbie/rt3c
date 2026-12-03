//! The right panel's diff of a turn's changes: the toolbar with the turn picker and layout
//! toggle, each changed file's header with its `+N -N`, and the diff itself, stacked or split.
//! Upstream: `apps/web/src/components/DiffPanel.tsx` (the default turn-diff view) and
//! `apps/web/src/components/DiffPanelShell.tsx` at `UPSTREAM`.
//!
//! Out of scope for this card: git branch, commit and uncommitted scopes, per-repository
//! sections, review comments and actions, the file tree, test-file hiding, whitespace
//! filtering, copy-path, and opening a file in the editor. The turn menu lists the same turns
//! upstream's does; its "Turn" submenu keeps upstream's two-level shape.

mod file_header;
mod header;
mod icons;
mod kit;
mod scenes;
mod skeleton;
mod state;

use rune::{Cx, El, Tx, col, row, text};
use rune_kit::diff::{DiffView, FoldRow};
use t3_kernel::{AppState, Feature, Region, TurnDiff, TurnPatch, View};
use t3_ui::{palette, type_scale};

use crate::state::DiffPanelState;

pub const FEATURES: &[Feature] = &[Feature {
    id: "diff-panel",
    region: Region::RightPanel,
    order: 0,
    view,
}];

#[allow(clippy::type_complexity)]
pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("diff-panel-default", scenes::default),
    ("diff-panel-unified", scenes::unified),
    ("diff-panel-split", scenes::split),
    ("diff-panel-loading", scenes::loading),
    ("diff-panel-failed", scenes::failed),
    ("diff-panel-no-changes", scenes::no_changes),
    ("diff-panel-no-turns", scenes::no_turns),
    ("diff-panel-truncated", scenes::truncated),
    ("diff-panel-reveal-file", scenes::reveal_file),
    ("diff-panel-turn-menu", scenes::turn_menu),
    ("diff-panel-light", scenes::light),
];

fn view(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    if !s.right_panel_open {
        return None;
    }
    // The panel inspects a thread's turns; with no thread open there is nothing to diff.
    s.selected_thread()?;
    let p = palette(s.dark);
    let selected = state::selected_turn(s);
    let latest = s.model.turn_diffs.first();
    let (tools, popup) = header::view(s, &p, selected, latest);

    let mut root = col()
        .key("diff-panel")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.bg)
        .child(tools)
        .child(body(s, &p, selected));
    if let Some(popup) = popup {
        root = root.child(popup);
    }
    Some(root)
}

fn body(s: &AppState, p: &t3_ui::Palette, selected: Option<&TurnDiff>) -> El {
    let Some(turn) = selected else {
        return centered(p, "No completed turns yet.");
    };
    match &turn.patch {
        TurnPatch::Loading => skeleton::loading(p, "Loading checkpoint diff..."),
        TurnPatch::Failed(message) => col()
            .key("diff-panel/failed")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .fill(p.bg)
            .child(
                row()
                    .key("diff-panel/failed-message")
                    .w_full()
                    .px(12.0)
                    .pt(8.0)
                    .child(
                        text(message.clone())
                            .font(type_scale::XS)
                            .color(p.destructive),
                    ),
            )
            .child(centered(p, "No patch available for this selection.")),
        TurnPatch::Loaded { files, .. } if files.is_empty() => {
            centered(p, "No net changes in this selection.")
        }
        TurnPatch::Loaded { truncated, .. } => {
            if s.slots.get::<DiffPanelState>().is_none() {
                // First frame: mount the loading body, whose on_mount builds the diff view.
                return skeleton::loading(p, "Loading checkpoint diff...")
                    .on_mount(|s: &mut AppState, tx: &mut Tx| state::sync(s, tx));
            }
            let mut panel = col()
                .key(body_key(s, turn))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .on_mount(|s: &mut AppState, tx: &mut Tx| state::sync(s, tx));
            if *truncated {
                panel = panel.child(banner(
                    p,
                    "This preview exceeds the size limit. Changes shown are incomplete.",
                ));
            }
            panel.child(diff_view(s))
        }
    }
}

fn diff_view(s: &AppState) -> El {
    let k = kit::kit(s);
    DiffView::new(
        |s: &AppState| {
            &s.slots
                .get::<DiffPanelState>()
                .expect("the body mounts its state before drawing the diff")
                .diff
        },
        |s: &mut AppState| &mut s.slots.get_mut::<DiffPanelState>().diff,
    )
    .key("diff-panel/diff")
    .fold_row(FoldRow::LineInfo)
    .file_header(|s: &AppState, file, collapsed| {
        file_header::view(s, &palette(s.dark), file, collapsed)
    })
    .build(s, &k)
}

/// A stable key for the body. The patch fingerprint makes a new patch (or a new turn, or a file
/// to reveal) remount the body, whose `on_mount` rebuilds the diff view.
fn body_key(s: &AppState, turn: &TurnDiff) -> String {
    let file = s.diff.file.as_deref().unwrap_or("");
    format!(
        "diff-panel/body/{}:{}:{file}",
        turn.run.0,
        state::revision(turn)
    )
}

fn banner(p: &t3_ui::Palette, label: &str) -> El {
    row()
        .key("diff-panel/banner")
        .w_full()
        .px(12.0)
        .py(6.0)
        .fill(p.muted)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .border_layout()
        .child(
            // TODO(t3-ui): --text-2xs (11 pt); `type_scale` stops at XS (12 pt).
            text(label.to_string())
                .font(type_scale::XS)
                .color(p.muted_fg),
        )
}

fn centered(p: &t3_ui::Palette, label: &str) -> El {
    col()
        .key("diff-panel/empty")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(p.bg)
        .center()
        .child(
            text(label.to_string())
                .font(type_scale::XS)
                .color(p.muted_fg)
                .opacity(0.7),
        )
}
