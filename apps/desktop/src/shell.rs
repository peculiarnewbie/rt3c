//! The window layout. Mirrors upstream `apps/web/src/components/AppSidebarLayout.tsx` and
//! `ChatView.tsx`: sidebar | (header, timeline, composer) | right panel, overlays on top.

use rune::{Cx, El, col, el, row, text};
use t3_kernel::{AppState, Region};
use t3_ui::primitives;
use t3_ui::{palette, type_scale};

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    crate::intents::observe_system_dark(s, cx.system_dark());
    let p = palette(s.dark);
    if s.route == t3_kernel::Route::Gallery {
        return gallery(s);
    }
    let main = col()
        .key("main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(p.bg)
        .child(region_view(s, cx, Region::ChatHeader))
        .child(chat_canvas(s, cx));
    let mut body = row().key("shell").w_full().h_full().fill(p.bg);
    if s.sidebar_open {
        body = body.child(
            // Upstream's `--sidebar-width` is `16rem` including the sidebar's 1 pt right border:
            // 255 pt of content plus the rule below.
            col()
                .key("shell/sidebar")
                .w(255.0)
                .h_full()
                .child(region_view(s, cx, Region::Sidebar)),
        );
        body = body.child(el().w(1.0).h_full().fill(p.border));
    }
    body = body.child(main);
    if s.right_panel_open {
        body = body.child(el().w(1.0).h_full().fill(p.border));
        body = body.child(
            col()
                .key("shell/right")
                .w(420.0)
                .h_full()
                .child(region_view(s, cx, Region::RightPanel)),
        );
    }
    let mut root = el().key("root").w_full().h_full().child(body);
    for f in crate::features()
        .iter()
        .filter(|f| f.region == Region::Overlay)
    {
        if let Some(v) = (f.view)(s, cx) {
            root = root.child(v);
        }
    }
    root
}

/// The chat canvas under the header (upstream `ChatCanvas`): the timeline and the composer, with
/// [`Region::ChatOverlay`] laid over both. While the thread details card shows inline, the chat
/// column narrows and moves left to clear it: both lanes get `t3_kernel::canvas`'s `inset_end`
/// as right padding, as upstream adds `--chat-lane-inset-end` to their inline padding.
fn chat_canvas(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let size = cx.layout_size(t3_kernel::canvas::CANVAS_KEY).unwrap_or([0.0, 0.0]);
    let inset_end = s.chat_canvas(size).lane.inset_end;
    let mut canvas = col()
        .key(t3_kernel::canvas::CANVAS_KEY)
        .w_full()
        .grow(1.0)
        .min_h(0.0);
    for region in [Region::Timeline, Region::Composer] {
        let lane = region_view(s, cx, region).pr(inset_end);
        canvas = canvas.child(lane);
    }
    let mut overlay = el()
        .key("shell/chat-overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    for f in crate::features()
        .iter()
        .filter(|f| f.region == Region::ChatOverlay)
    {
        if let Some(v) = (f.view)(s, cx) {
            overlay = overlay.child(v);
        }
    }
    canvas.child(overlay)
}

/// Every feature registered for `region`, in order; a labelled placeholder when none is built yet.
fn region_view(s: &AppState, cx: &mut Cx<AppState>, region: Region) -> El {
    let grows = matches!(
        region,
        Region::Timeline | Region::Sidebar | Region::RightPanel
    );
    let mut out = col().key(format!("region/{region:?}")).w_full().min_h(0.0);
    if grows {
        out = out.grow(1.0);
    }
    // A placeholder only marks a region with no feature built for it. A built feature that
    // returns `None` (the chat header on Home) means the region is empty on purpose.
    let mut built = false;
    for f in crate::features().iter().filter(|f| f.region == region) {
        built = true;
        if let Some(v) = (f.view)(s, cx) {
            out = out.child(v);
        }
    }
    if !built {
        let p = palette(s.dark);
        out = out.child(
            el().w_full()
                .h(if grows { 0.0 } else { 44.0 })
                .grow(if grows { 1.0 } else { 0.0 })
                .center()
                .child(
                    text(format!("{region:?} not built yet"))
                        .font(type_scale::XS)
                        .color(p.muted_fg),
                ),
        );
    }
    out
}

/// Every primitive's story under its name, for `--scene ui-gallery`.
fn gallery(s: &AppState) -> El {
    let p = palette(s.dark);
    let mut list = col().key("gallery").w_full().gap(20.0).padding(24.0);
    for (name, story) in primitives::stories() {
        list = list.child(
            col()
                .key(format!("gallery/{name}"))
                .gap(8.0)
                .child(text(name).font(type_scale::XS_MEDIUM).color(p.muted_fg))
                .child(story(&p)),
        );
    }
    col()
        .key("root")
        .w_full()
        .h_full()
        .fill(p.bg)
        .scroll(rune::ScrollSpec::default())
        .child(list)
}
