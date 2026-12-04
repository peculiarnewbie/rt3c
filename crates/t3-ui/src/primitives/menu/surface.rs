//! Ported from upstream `apps/web/src/components/ui/menu.tsx` (T3 Code 23edd5bf83):
//! `Menu`, `MenuPopup` and `MenuSubPopup` — the anchored `dropdown-glass` surface, its 4 pt
//! padded scroll viewport, and the trigger's `aria-expanded` / `aria-haspopup` / `aria-controls`.
//!
//! A menu is controlled: the caller owns whether it is open and draws the popup at the root of
//! the view (so no scrolling ancestor clips it). With [`Menu::on_close`] the open popup is
//! modal, closes on Escape or an outside press, and returns focus to its trigger.

use std::rc::Rc;

use crate::palette::over;
use crate::Palette;
use rune::{Align, El, HasPopup, ScrollSpec, Shadow, Side, Tx, col, el};

use super::rows::{Action, MenuEntry, MenuItem};

/// `MenuPopup`'s `width` prop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuWidth {
    /// `min-w-[min(10rem,calc(100vw-2rem))]`: content-sized, at least 160 pt.
    #[default]
    Default,
    /// `w-max min-w-0`: content-sized, no minimum.
    Content,
}

/// A dropdown menu (`Menu` and `MenuPopup`), generic over the app's state type.
pub struct Menu<S> {
    key: String, trigger: Option<El>, anchor: Option<String>, open: bool, side: Side,
    align: Align, side_offset: f32, width: MenuWidth, min_width: f32, label: Option<String>,
    entries: Vec<MenuEntry<S>>, close: Option<Action<S>>,
}

impl<S: 'static> Menu<S> {
    /// A menu whose trigger, popup and rows are keyed under `key`.
    pub fn new(key: impl Into<String>) -> Self {
        Menu {
            key: key.into(), trigger: None, anchor: None, open: false, side: Side::Bottom,
            align: Align::Center, side_offset: 4.0, width: MenuWidth::Default, min_width: 0.0,
            label: None, entries: Vec::new(), close: None,
        }
    }
    /// The element the popup hangs from (`MenuTrigger`).
    pub fn trigger(mut self, trigger: El) -> Self { self.trigger = Some(trigger); self }
    /// The anchor key when the trigger is drawn elsewhere (defaults to `{key}-trigger`).
    pub fn anchor(mut self, key: impl Into<String>) -> Self { self.anchor = Some(key.into()); self }
    /// Whether the popup is mounted.
    pub fn open(mut self, open: bool) -> Self { self.open = open; self }
    /// `side`, default bottom.
    pub fn side(mut self, side: Side) -> Self { self.side = side; self }
    /// `align`, default center as upstream's `MenuPopup`.
    pub fn align(mut self, align: Align) -> Self { self.align = align; self }
    /// `sideOffset`, default 4.
    pub fn side_offset(mut self, offset: f32) -> Self { self.side_offset = offset; self }
    /// The popup's width rule.
    pub fn width(mut self, width: MenuWidth) -> Self { self.width = width; self }
    /// A custom minimum width (the web passes `className="min-w-…"`).
    pub fn min_width(mut self, width: f32) -> Self { self.min_width = width.max(0.0); self }
    /// The menu's accessible name (`aria-label`).
    pub fn label(mut self, label: impl Into<String>) -> Self { self.label = Some(label.into()); self }
    /// One row.
    pub fn item(mut self, item: MenuItem<S>) -> Self { self.entries.push(MenuEntry::Item(item)); self }
    /// A `MenuSeparator`.
    pub fn separator(mut self) -> Self { self.entries.push(MenuEntry::Separator); self }
    /// A `MenuGroupLabel`.
    pub fn group_label(mut self, label: impl Into<String>) -> Self {
        self.entries.push(MenuEntry::Label { text: label.into(), inset: false }); self
    }
    /// A `MenuGroupLabel inset`, starting 32 pt in.
    pub fn group_label_inset(mut self, label: impl Into<String>) -> Self {
        self.entries.push(MenuEntry::Label { text: label.into(), inset: true }); self
    }
    /// Any prebuilt row, such as [`menu_search_input`](super::menu_search_input).
    pub fn custom(mut self, row: El) -> Self { self.entries.push(MenuEntry::Custom(row)); self }
    /// Escape, an outside press, or a row pick sets the app's flag false. The open popup is
    /// modal and hands focus back to its trigger when it unmounts.
    pub fn on_close(self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_close_tx(move |s: &mut S, _: &mut Tx| f(s))
    }
    /// [`Menu::on_close`] with the change's [`Tx`].
    pub fn on_close_tx(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.close = Some(Rc::new(f)); self
    }
    /// The trigger with its anchor key and `aria-expanded` / `aria-haspopup` / `aria-controls`.
    pub fn trigger_el(&self) -> El {
        let anchor = self.anchor.clone().unwrap_or_else(|| format!("{}-trigger", self.key));
        match &self.trigger {
            Some(t) => t.clone().key(anchor).expanded(self.open)
                .has_popup(HasPopup::Menu).controls(format!("{}-menu", self.key)),
            None => el().key(anchor).size(0.0, 0.0).a11y_hidden(),
        }
    }
    /// The open popup, anchored to the trigger; `None` when closed. Attach it at the root to
    /// escape a scrolling or clipping ancestor.
    pub fn popup(mut self, p: &Palette) -> Option<El> {
        if !self.open { return None; }
        let anchor = self.anchor.take().unwrap_or_else(|| format!("{}-trigger", self.key));
        let mut submenus = Vec::new();
        let mut surface = build_surface(p, &self.key, self.entries, SurfaceOpts {
            width: self.width, min_width: self.min_width, label: self.label.take(),
        }, &self.close, &mut submenus);
        for sub in submenus { surface = surface.child(sub); }
        if let Some(close) = &self.close {
            let (modal, escape) = (close.clone(), close.clone());
            surface = surface
                .modal_tx(true, move |s: &mut S, tx: &mut Tx| modal(s, tx))
                .on_escape(move |s: &mut S, tx: &mut Tx| escape(s, tx))
                .focus_return(anchor.clone());
        }
        Some(surface.anchored_fit(anchor, self.side, self.align, self.side_offset).anchored_round())
    }
    /// The trigger and, while open, the popup.
    pub fn build(self, p: &Palette) -> El {
        let trigger = self.trigger_el();
        let key = self.key.clone();
        let popup = self.popup(p);
        let mut root = el().key(format!("{key}-root")).w_fit().child(trigger);
        if let Some(popup) = popup { root = root.child(popup); }
        root
    }
}

pub(super) struct SurfaceOpts {
    pub(super) width: MenuWidth,
    pub(super) min_width: f32,
    pub(super) label: Option<String>,
}

pub(super) fn build_surface<S: 'static>(
    p: &Palette,
    key: &str,
    entries: Vec<MenuEntry<S>>,
    opts: SurfaceOpts,
    close: &Option<Action<S>>,
    submenus: &mut Vec<El>,
) -> El {
    let SurfaceOpts { width, min_width, label } = opts;
    let mut rows = col()
        .key(format!("{key}-rows"))
        .w_full()
        .padding(4.0)
        .items_stretch();
    for (index, entry) in entries.into_iter().enumerate() {
        rows = rows.child(entry.build(p, key, index, close, submenus));
    }
    let mut surface = col()
        .key(format!("{key}-menu"))
        .role("menu")
        .focus_group()
        .min_h(0.0)
        .radius(8.0)
        .fill(p.dropdown_glass)
        // `border: 1px solid color-mix(in srgb, var(--contrast-foreground) 10%, transparent)`
        .border(1.0, over(p.popover, p.fg, 0.10))
        .border_layout()
        .box_shadow(menu_shadow(p));
    if let Some(label) = label {
        surface = surface.label(label);
    }
    let min_width = match width {
        MenuWidth::Default => min_width.max(160.0),
        MenuWidth::Content => min_width,
    };
    if min_width > 0.0 {
        surface = surface.min_w(min_width);
    }
    surface = surface.child(
        col()
            .key(format!("{key}-scroll"))
            .w_full()
            .shrink()
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(rows),
    );
    for sub in submenus.drain(..) {
        surface = surface.child(sub);
    }
    surface
}

/// The menu's `0 16px 40px -18px` shadow (dark: 18 44 -18).
fn menu_shadow(p: &Palette) -> Shadow {
    Shadow {
        x: 0.0,
        y: if p.dark { 18.0 } else { 16.0 },
        blur: if p.dark { 44.0 } else { 40.0 },
        spread: -18.0,
        color: p.shadow_menu,
        inset: false,
    }
}
