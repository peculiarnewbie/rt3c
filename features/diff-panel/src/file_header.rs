//! A diff file's 32 pt header, inside the 44 pt row rune-kit's diff view reserves: the collapse
//! chevron, the file-state symbol, the path (with its old path for a rename), and `+N`/`-N`.
//! Upstream: `DiffPanel.tsx`'s `DiffFileCollapseToggle` and `renderHeaderFilenameSuffix`, and
//! `@pierre/diffs`'s `createFileHeaderElement` / `StyledDiffCodeView.tsx`'s header rules.

use rune::{Color, Direction, El, Icon, icon, row, text};
use rune_kit::diff::FileStatus;
use t3_kernel::AppState;
use t3_ui::{Palette, type_scale};

use crate::icons;
use crate::state::{self, DiffPanelState};

pub fn view(s: &AppState, p: &Palette, file: usize, collapsed: bool) -> El {
    let Some(state) = s.slots.get::<DiffPanelState>() else {
        return row();
    };
    let Some(diff) = state.diff.files().get(file) else {
        return row();
    };
    let path = diff.path().to_string();
    let (mark, ink) = status_mark(p, diff.status);
    let label = if collapsed {
        format!("Expand {path}")
    } else {
        format!("Collapse {path}")
    };

    let mut title = row()
        .key("diff-panel/file-title")
        .items_center()
        .gap(6.0)
        .min_w(0.0)
        .shrink();
    if let (FileStatus::Renamed | FileStatus::Copied, Some(old)) =
        (diff.status, diff.old_path.as_deref())
    {
        title = title
            .child(
                text(old.to_owned())
                    .key("diff-panel/file-old")
                    .font(type_scale::XS)
                    .color(p.muted_fg)
                    .truncate_head()
                    .min_w(0.0)
                    .shrink()
                    .dir(Direction::Auto),
            )
            .child(
                text("→")
                    .key("diff-panel/file-arrow")
                    .font(type_scale::XS)
                    .color(p.muted_fg)
                    .shrink(),
            );
    }
    title = title.child(
        text(path.clone())
            .key("diff-panel/file-path")
            .font(type_scale::XS)
            .color(p.fg)
            .truncate_head()
            .min_w(0.0)
            .shrink()
            .dir(Direction::Auto),
    );

    let mut header = row()
        .key(format!("diff-panel/file/{path}"))
        .w_full()
        .h_full()
        .pl(8.0)
        .pr(12.0)
        .gap(6.0)
        .center_y()
        .role("button")
        .label(label)
        .expanded(!collapsed)
        .focusable(true)
        .focus_ring(2.0, -2.0, p.primary)
        .hover_group()
        .hover_fill(p.accent)
        .on_press(move |s: &mut AppState| state::toggle_file(s, file))
        .child(
            row()
                .key("diff-panel/file-chevron")
                .size(20.0, 20.0)
                .center()
                .child(
                    icon(
                        if collapsed {
                            &icons::CHEVRON_RIGHT
                        } else {
                            &icons::CHEVRON_DOWN
                        },
                        16.0,
                    )
                    .color(p.muted_fg)
                    .opacity(0.8),
                ),
        )
        .child(
            row()
                .key("diff-panel/file-state")
                .size(20.0, 20.0)
                .center()
                .child(icon(mark, 18.0).color(ink)),
        )
        .child(title)
        .child(row().key("diff-panel/file-space").grow(1.0).a11y_hidden());

    let (additions, deletions) = (diff.additions(), diff.deletions());
    header = header
        .child(
            text(format!("+{additions}"))
                .key("diff-panel/file-additions")
                .font(type_scale::XS.mono())
                // --diff-addition-foreground is emerald-400/700, the palette's success_fg.
                .color(p.success_fg),
        )
        .child(
            text(format!("-{deletions}"))
                .key("diff-panel/file-deletions")
                .font(type_scale::XS.mono())
                .color(p.destructive),
        );
    header
}

fn status_mark(p: &Palette, status: FileStatus) -> (&'static Icon, Color) {
    match status {
        FileStatus::Added => (
            // --diff-addition is emerald-500, the palette's success.
            &icons::SYMBOL_ADDED,
            p.success,
        ),
        FileStatus::Deleted => (&icons::SYMBOL_DELETED, p.destructive),
        // Pierre paints rename-pure as `diffs-modified-base`; `--primary` is the nearest blue.
        FileStatus::Renamed | FileStatus::Copied => (&icons::SYMBOL_MOVED, p.primary),
        FileStatus::Modified => (&icons::SYMBOL_MODIFIED, p.primary),
    }
}
