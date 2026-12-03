//! The diff panel's loading skeleton: a file header, a fold separator and three code lines,
//! then two more file headers. Upstream: `DiffPanelShell.tsx`'s `DiffPanelLoadingState`,
//! `DiffFileHeaderSkeleton` and `DiffCodeLineSkeleton`.
//!
//! TODO(t3-ui): `Skeleton` is `--muted-foreground` at 15% and animates under reduced motion
//! settings; `Palette` has no translucent token and the framework rule is no idle animation, so
//! the blocks are opaque `--input`.

use rune::{El, col, el, row};
use t3_ui::Palette;

const BLOCK: f32 = 10.0;

/// A centred status block (the visible skeletons are decorative; the label is announced).
pub fn loading(p: &Palette, label: &str) -> El {
    col()
        .key("diff-panel/loading")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(p.bg)
        .role("status")
        .label(label.to_string())
        .child(file_header(p, 0, 170.0))
        .child(fold_row(p))
        .child(
            col()
                .key("diff-panel/loading-code")
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(8.0)
                .a11y_hidden()
                .child(code_line(p, 0, 170.0))
                .child(code_line(p, 1, 230.0))
                .child(code_line(p, 2, 140.0)),
        )
        .child(file_header(p, 1, 140.0))
        .child(file_header(p, 2, 200.0))
}

fn pill(p: &Palette, w: f32, h: f32) -> El {
    el().size(w, h).radius(h / 2.0).fill(p.input).a11y_hidden()
}

fn file_header(p: &Palette, index: usize, title: f32) -> El {
    row()
        .key(format!("diff-panel/loading-file/{index}"))
        .w_full()
        .h(32.0)
        .pl(8.0)
        .pr(12.0)
        .gap(8.0)
        .center_y()
        .a11y_hidden()
        .child(
            row()
                .key(format!("diff-panel/loading-chevron/{index}"))
                .size(20.0, 20.0)
                .center()
                .child(pill(p, BLOCK, BLOCK)),
        )
        .child(pill(p, 20.0, 20.0))
        .child(pill(p, title, 12.0))
        .child(
            row()
                .key(format!("diff-panel/loading-space/{index}"))
                .grow(1.0),
        )
        .child(pill(p, 20.0, 12.0))
        .child(pill(p, 20.0, 12.0))
}

fn fold_row(p: &Palette) -> El {
    row()
        .key("diff-panel/loading-fold")
        .w_full()
        .h(24.0)
        .pl(8.0)
        .pr(12.0)
        .gap(8.0)
        .center_y()
        .a11y_hidden()
        .child(el().grow(1.0).h(1.0).fill(p.border))
        .child(pill(p, 96.0, BLOCK))
        .child(el().grow(1.0).h(1.0).fill(p.border))
}

fn code_line(p: &Palette, index: usize, width: f32) -> El {
    row()
        .key(format!("diff-panel/loading-line/{index}"))
        .w_full()
        .gap(12.0)
        .center_y()
        .a11y_hidden()
        .child(pill(p, 20.0, BLOCK))
        .child(pill(p, width, BLOCK))
}
