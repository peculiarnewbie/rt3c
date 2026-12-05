//! The Working, Snoozed and Settled shelf headers and the Settled shelf's "Show more" row.
//! Upstream `apps/web/src/components/sidebar/SidebarListMarkers.tsx` (`SidebarSectionHeader`),
//! `apps/web/src/components/ui/collapsible-section-header.tsx` and `REVEAL_ROW_CLASS_NAME` in
//! `Sidebar.tsx`.

use rune::{El, TextStyle, el, icon, row, text};
use t3_kernel::AppState;
use t3_ui::{Palette, type_scale};

use crate::SidebarState;
use t3_ui::icons;

/// A shelf's header: label, count and a chevron that turns down when open. Pressing it opens
/// or closes the shelf (`CollapsibleSectionHeader`, muted tone, `mx-0.5 h-8`). A drag over the
/// Settled shelf gives it the accent tone (`tone="accent"`).
pub fn header(
    p: &Palette,
    shelf: &str,
    label: &'static str,
    count: usize,
    expanded: bool,
    highlighted: bool,
    toggle: fn(&mut SidebarState),
) -> El {
    let color = if highlighted {
        p.primary
    } else {
        p.sidebar_muted_fg
    };
    row()
        .key(format!("sidebar/shelf/{shelf}"))
        .role("button")
        .label(format!("{label}, {count}"))
        .expanded(expanded)
        .focusable(true)
        .mx(2.0)
        .h(32.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .child(
            text(label)
                .font(type_scale::XS_MEDIUM)
                .color(color)
                .truncate(),
        )
        // The rule is drawn invisible when a count follows, so it only spaces the count out.
        .child(el().h(1.0).min_w(8.0).grow(1.0))
        .child(
            text(count.to_string())
                .font(TextStyle {
                    features: "'tnum' 1",
                    ..type_scale::XS
                })
                .color(color),
        )
        .child(
            icon(&icons::CHEVRON_DOWN, 12.0)
                .color(color)
                .icon_rotation(if expanded {
                    0.0
                } else {
                    -std::f32::consts::FRAC_PI_2
                }),
        )
        .on_press(move |s: &mut AppState| toggle(s.slots.get_mut::<SidebarState>()))
}

/// "Show N more" under an open Settled shelf with more rows than it lists.
pub fn show_more(p: &Palette, count: usize, more: fn(&mut SidebarState)) -> El {
    let label = format!("Show {count} more");
    row()
        .key("sidebar/shelf/settled/more")
        .role("button")
        .label(label.clone())
        .focusable(true)
        .w_full()
        .h(36.0)
        .px(10.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .hover_fill(p.sidebar_row_hover)
        .child(icon(&icons::CHEVRON_DOWN, 16.0).color(p.sidebar_muted_fg))
        .child(text(label).font(type_scale::SM).color(p.sidebar_muted_fg))
        .on_press(move |s: &mut AppState| more(s.slots.get_mut::<SidebarState>()))
}
