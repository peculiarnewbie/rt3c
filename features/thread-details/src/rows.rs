//! The card's row controls: `ThreadDetailsControl`'s `row`, `select` and split `primary` /
//! `secondary` parts and the locked row, with `threadDetailsPanelStyles.ts`'s sizes. Upstream:
//! `apps/web/src/components/chat/ThreadDetailsControl.tsx` and `threadDetailsPanelStyles.ts`.

use rune::{El, HasPopup, Icon, TextStyle, el, icon, row, text};
use t3_kernel::AppState;
use t3_ui::{Palette, icons, type_scale};

/// `h-8`.
pub const ROW_H: f32 = 32.0;
/// `THREAD_DETAILS_PANEL_ROW_CONTENT_CLASS`: `gap-2.5 px-2.5`.
const ROW_PAD: f32 = 10.0;
const ROW_GAP: f32 = 10.0;
/// `THREAD_DETAILS_PANEL_ICON_CLASS`: `size-4`.
const ICON: f32 = 16.0;
/// The split `secondary` part and the select icon: `w-8`.
const SIDE_W: f32 = 32.0;
/// `rounded-lg`.
const RADIUS: f32 = 8.0;

/// `text-[13px] font-medium`.
// TODO(t3-ui): a 13 px medium style (`text-[13px] font-medium`); this is `SM_TIGHT` at 500.
pub const LABEL: TextStyle = TextStyle {
    weight: 500.0,
    ..type_scale::SM_TIGHT
};

/// The rows' ink, `text-foreground/80`.
// TODO(t3-ui): `text-foreground/80`; the foreground at 80% alpha here.
pub fn ink(p: &Palette) -> rune::Color {
    p.fg.alpha(0.8)
}

/// The resting-transparent rows' pointer fill: `hover:bg-black/[0.035]`,
/// `dark:hover:bg-white/[0.08]` over the card.
// TODO(t3-ui): the details rows' hover fill; `card_edge` is the closest flattened token.
pub fn hover(p: &Palette) -> rune::Color {
    p.card_edge
}

/// A muted 16 pt row icon (`THREAD_DETAILS_PANEL_ICON_CLASS`).
pub fn row_icon(key: String, mark: &'static Icon, p: &Palette) -> El {
    icon(mark, ICON).key(key).color(p.muted_fg)
}

/// The row label (`THREAD_DETAILS_PANEL_LABEL_CLASS`, truncating).
pub fn label(key: String, s: impl Into<String>, p: &Palette) -> El {
    text(s.into())
        .key(key)
        .font(LABEL)
        .color(ink(p))
        .shrink()
        .min_w(0.0)
        .truncate()
}

/// The chevron of a split or select row (`THREAD_DETAILS_PANEL_CHEVRON_CLASS`).
fn chevron(key: String, p: &Palette) -> El {
    icon(&icons::CHEVRON_DOWN, ICON).key(key).color(p.muted_fg)
}

/// A pressable content strip: `px-2.5 gap-2.5`, the row's height, its hover fill.
fn pressable(key: String, name: String, p: &Palette) -> El {
    row()
        .key(key)
        .role("button")
        .label(name)
        .focusable(true)
        .h(ROW_H)
        .px(ROW_PAD)
        .gap(ROW_GAP)
        .center_y()
        .radius(RADIUS)
        .hover_fill(hover(p))
        .press_fill(hover(p))
        .focus_ring(2.0, -2.0, p.ring)
}

/// `part="row"`: one full-width button.
pub fn button_row(
    key: &str,
    name: impl Into<String>,
    p: &Palette,
    children: Vec<El>,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    let mut r = pressable(key.into(), name.into(), p)
        .w_full()
        .min_w(0.0)
        .on_press(on_press);
    for c in children {
        r = r.child(c);
    }
    r
}

/// A split control (`THREAD_DETAILS_PANEL_SPLIT_GROUP_CLASS`): the primary action, a hairline
/// that upstream shows only while the pair is in use, and the 32 pt chevron button. The select
/// row (`part="select"`) draws the same way. `menu` is the chevron's press: `None` leaves it
/// inert (rt3c has none of these menus yet).
pub fn split_row(
    key: &str,
    name: impl Into<String>,
    menu_name: &str,
    p: &Palette,
    children: Vec<El>,
    on_press: Option<Box<dyn Fn(&mut AppState)>>,
) -> El {
    let mut primary = pressable(format!("{key}/primary"), name.into(), p)
        .grow(1.0)
        .min_w(0.0);
    if let Some(f) = on_press {
        primary = primary.on_press(move |s: &mut AppState| f(s));
    }
    for c in children {
        primary = primary.child(c);
    }
    let secondary = row()
        .key(format!("{key}/menu"))
        .role("button")
        .label(menu_name.to_owned())
        .has_popup(HasPopup::Menu)
        .focusable(true)
        .w(SIDE_W)
        .h(ROW_H)
        .center()
        .radius(RADIUS)
        .hover_fill(hover(p))
        .focus_ring(2.0, -2.0, p.ring)
        .child(chevron(format!("{key}/chevron"), p));
    row()
        .key(key.to_owned())
        .role("group")
        .w_full()
        .min_w(0.0)
        .center_y()
        .radius(RADIUS)
        .child(primary)
        // `THREAD_DETAILS_PANEL_SPLIT_SEPARATOR_CLASS`: transparent at rest.
        .child(el().key(format!("{key}/separator")).w(1.0).h(16.0).a11y_hidden())
        .child(secondary)
}

/// `THREAD_DETAILS_PANEL_LOCKED_ROW_CLASS`: a row that isn't a control.
pub fn locked_row(key: &str, name: impl Into<String>, children: Vec<El>) -> El {
    let mut r = row()
        .key(key.to_owned())
        .label(name.into())
        .w_full()
        .min_w(0.0)
        .h(ROW_H)
        .px(ROW_PAD)
        .gap(ROW_GAP)
        .center_y();
    for c in children {
        r = r.child(c);
    }
    r
}
