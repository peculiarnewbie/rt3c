//! Ported from upstream `apps/web/src/components/ui/menu.tsx` (T3 Code 23edd5bf83).
//!
//! A controlled dropdown: `Menu::new(key).trigger(el).open(s.menu_open)`. `on_close` makes the
//! open popup modal, closes it on Escape or an outside press, and returns focus to the trigger;
//! pressing a plain row runs its handler and closes too.
//!
//! The popup is `dropdown-glass`: rounded 8, a 10% foreground border, the web's
//! `0 16px 40px -18px` shadow, a 4 pt padded scroll viewport, and rows that are 28 pt high with
//! a 4 pt radius. A row highlights with `--accent` under the pointer or arrow keys; Up/Down wrap
//! through a `menu` focus group, Home/End jump to its ends, Return presses, and Escape dismisses.
//!
//! TODO(t3-ui): the glass popover (83.6% `--popover` over a blurred backdrop) and the dark 80%
//! shadow have no tokens here, and a `Palette` carries no light/dark bit. This draws opaque
//! `--popover` (the web's no-backdrop-filter fallback) with the light shadow. Separators and the
//! search underline use `--input`, because the palette's `--border` is flattened onto the black
//! canvas and disappears on the dark popover. `--destructive-foreground` also has no token, so
//! destructive rows use `--destructive`.

use std::rc::Rc;
use std::time::Duration;

use crate::palette::over;
use crate::{Palette, type_scale};
use rune::{
    Align, Color, El, HasPopup, Icon, Key, KeyEvent, Mods, ScrollSpec, Shadow, Side, Tx, col, el,
    icon, row, spacer, text,
};

/// `MenuPopup`'s `width` prop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuWidth {
    /// `min-w-[min(10rem,calc(100vw-2rem))]`: content-sized, at least 160 pt.
    #[default]
    Default,
    /// `w-max min-w-0`: content-sized, no minimum.
    Content,
}

/// `MenuItem`'s `density` prop; touch is the coarse-pointer 40 pt row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemDensity {
    #[default]
    Default,
    Touch,
}

/// `MenuItem`'s `variant` prop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemVariant {
    #[default]
    Default,
    Destructive,
    /// The compact ghost-button row (`h-auto min-h-7 w-full sm:text-xs`).
    Ghost,
}

/// `MenuCheckboxItem`'s `variant` prop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckboxVariant {
    /// A 16 pt leading column with a 16 pt check.
    #[default]
    Default,
    /// `grid-cols-[0.625rem_...]`: a 10 pt column with a 14 pt check.
    Icon,
    /// A trailing 22 x 14 switch, `--primary` when on and `--input` when off.
    Switch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    Checkbox,
    Radio,
}

type Action<S> = Rc<dyn Fn(&mut S, &mut Tx)>;
type Select<S> = Box<dyn Fn(&mut S, &mut Tx)>;
type Toggle<S> = Rc<dyn Fn(&mut S, bool)>;

/// A menu row: an item, a checkbox, a radio choice, or a submenu trigger.
pub struct MenuItem<S> {
    label: String, key: Option<String>, icon: Option<&'static Icon>, shortcut: Option<String>,
    detail: Option<String>, inset: bool, density: ItemDensity, variant: ItemVariant,
    disabled: bool, kind: Kind, checked: bool, checkbox_variant: CheckboxVariant,
    radio_indicator: bool, close_on_select: Option<bool>,
    select: Option<Select<S>>, submenu: Option<Submenu<S>>,
}

struct Submenu<S> {
    entries: Vec<MenuEntry<S>>,
    open: bool,
    toggle: Option<Toggle<S>>,
}

impl<S: 'static> MenuItem<S> {
    /// A `MenuItem` with `label` as its content.
    pub fn new(label: impl Into<String>) -> Self {
        MenuItem {
            label: label.into(), key: None, icon: None, shortcut: None, detail: None,
            inset: false, density: ItemDensity::Default, variant: ItemVariant::Default,
            disabled: false, kind: Kind::Plain, checked: false,
            checkbox_variant: CheckboxVariant::Default, radio_indicator: false,
            close_on_select: None, select: None, submenu: None,
        }
    }
    /// An explicit element key (defaults to `{menu}-item{index}`).
    pub fn key(mut self, key: impl Into<String>) -> Self { self.key = Some(key.into()); self }
    /// A 16 pt leading icon, muted unless the row is destructive.
    pub fn icon(mut self, icon: &'static Icon) -> Self { self.icon = Some(icon); self }
    /// The trailing key chord (`MenuShortcut`).
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self { self.shortcut = Some(shortcut.into()); self }
    /// A trailing non-key value (`MenuItemDetail`), such as a time.
    pub fn detail(mut self, detail: impl Into<String>) -> Self { self.detail = Some(detail.into()); self }
    /// `data-inset`: start the row 32 pt in, aligning it under a checkbox's label.
    pub fn inset(mut self, inset: bool) -> Self { self.inset = inset; self }
    /// `density="touch"`: 40 pt rows for coarse pointers.
    pub fn density(mut self, density: ItemDensity) -> Self { self.density = density; self }
    /// `variant`: destructive ink, or the compact ghost-button row.
    pub fn variant(mut self, variant: ItemVariant) -> Self { self.variant = variant; self }
    /// `data-disabled`: dimmed to 64%, not focusable, and unpressed.
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    /// The checkbox's indicator variant.
    pub fn checkbox_variant(mut self, variant: CheckboxVariant) -> Self { self.checkbox_variant = variant; self }
    /// A trailing 14 pt check (`MenuRadioItemIndicator`).
    pub fn radio_indicator(mut self, show: bool) -> Self { self.radio_indicator = show; self }
    /// Whether picking closes the menu (plain rows default true, choice rows false).
    pub fn close_on_select(mut self, close: bool) -> Self { self.close_on_select = Some(close); self }
    /// A `MenuCheckboxItem`; checkbox picks keep the menu open.
    pub fn checkbox(mut self, checked: bool) -> Self { self.kind = Kind::Checkbox; self.checked = checked; self }
    /// A `MenuRadioItem`; radio picks keep the menu open, as upstream's default.
    pub fn radio(mut self, checked: bool) -> Self { self.kind = Kind::Radio; self.checked = checked; self }
    /// Runs when the row is picked. A plain row then closes the menu.
    pub fn on_select(self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_select_tx(move |s: &mut S, _: &mut Tx| f(s))
    }
    /// [`MenuItem::on_select`] with the change's [`Tx`].
    pub fn on_select_tx(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.select = Some(Box::new(f)); self
    }
    /// A submenu (`MenuSub`): `entries` open beside the row when `open`. Hover opens it after
    /// 200 ms; Right, Return or Space open it and move focus into it; Left or Escape inside it
    /// close it and return focus to the row.
    pub fn submenu(mut self, entries: Vec<MenuEntry<S>>, open: bool) -> Self {
        self.submenu = Some(Submenu { entries, open, toggle: None }); self
    }
    /// Stores whether this row's submenu is open (the same field as [`MenuItem::submenu`]).
    pub fn on_submenu(mut self, f: impl Fn(&mut S, bool) + 'static) -> Self {
        if let Some(sub) = &mut self.submenu { sub.toggle = Some(Rc::new(f)); }
        self
    }
}

/// One child of a menu: an item, a separator, a group label, or a caller's row.
pub enum MenuEntry<S> {
    Item(MenuItem<S>),
    Separator,
    Label { text: String, inset: bool },
    Custom(El),
}

impl<S: 'static> MenuEntry<S> {
    fn build(
        self,
        p: &Palette,
        menu_key: &str,
        index: usize,
        close: &Option<Action<S>>,
        submenus: &mut Vec<El>,
    ) -> El {
        match self {
            MenuEntry::Item(item) => item.build(p, menu_key, index, close, submenus),
            MenuEntry::Separator => menu_separator(p),
            MenuEntry::Label { text: label, inset } => menu_group_label(p, label, inset),
            MenuEntry::Custom(e) => e,
        }
    }
}

impl<S: 'static> MenuItem<S> {
    fn build(
        self,
        p: &Palette,
        menu_key: &str,
        index: usize,
        close: &Option<Action<S>>,
        submenus: &mut Vec<El>,
    ) -> El {
        let key = self
            .key
            .clone()
            .unwrap_or_else(|| format!("{menu_key}-item{index}"));
        let destructive = self.variant == ItemVariant::Destructive;
        let ghost = self.variant == ItemVariant::Ghost;
        let switch = self.kind == Kind::Checkbox && self.checkbox_variant == CheckboxVariant::Switch;
        let fg = if destructive { p.destructive } else { p.fg };
        let min_h = match self.density {
            ItemDensity::Default => 28.0,
            ItemDensity::Touch => 40.0,
        };
        let has_submenu = self.submenu.is_some();

        let mut r = row()
            .key(key.clone())
            .label(self.label.clone())
            .min_h(min_h)
            .center_y()
            .focus_highlight(accent(p))
            .no_focus_ring();
        r = if ghost {
            // `buttonVariants({ variant: "ghost", size: "compact" })` with `h-auto min-h-7
            // w-full sm:text-xs`: a transparent 1 px border, 7 pt inline padding, 12 pt medium.
            r.role("menuitem")
                .w_full()
                .px(7.0)
                .py(4.0)
                .gap(6.0)
                .radius(6.0)
                .border(1.0, Color::TRANSPARENT)
                .border_layout()
        } else {
            let role = match self.kind {
                Kind::Checkbox => "menuitemcheckbox",
                Kind::Radio => "menuitemradio",
                Kind::Plain => "menuitem",
            };
            // `flex min-h-8 ... sm:min-h-7 cursor-pointer select-none items-center gap-2
            // rounded-sm px-2 py-1 text-base ... sm:text-sm`.
            let r = r
                .role(role)
                .pl(if self.inset { 32.0 } else { 8.0 })
                .pr(if switch {
                    6.0
                } else if self.kind == Kind::Checkbox {
                    16.0
                } else {
                    8.0
                })
                .py(4.0)
                .gap(if switch { 16.0 } else { 8.0 })
                .radius(4.0);
            if self.kind == Kind::Radio && self.checked {
                r.fill(over(p.popover, p.fg, 0.08))
            } else {
                r
            }
        };
        if self.kind != Kind::Plain {
            r = r.checked(self.checked);
        }

        if switch {
            r = r
                .child(
                    text(self.label.clone())
                        .font(type_scale::SM)
                        .color(fg)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(switch_track(p, self.checked));
        } else if self.kind == Kind::Checkbox {
            let icon_col = if self.checkbox_variant == CheckboxVariant::Icon {
                10.0
            } else {
                16.0
            };
            let icon_size = if self.checkbox_variant == CheckboxVariant::Icon {
                14.0
            } else {
                16.0
            };
            let mut indicator = el().w(icon_col).h(16.0).center().a11y_hidden();
            if self.checked {
                let mut check = icon(&CHECK, icon_size).color(p.fg);
                if self.checkbox_variant == CheckboxVariant::Icon {
                    check = check.mx(-2.0);
                }
                indicator = indicator.child(check);
            }
            r = r.child(indicator).child(
                text(self.label.clone())
                    .font(type_scale::SM)
                    .color(fg)
                    .min_w(0.0)
                    .truncate(),
            );
        } else {
            if let Some(i) = self.icon {
                let mut icon_el = icon(i, 16.0).color(if destructive {
                    p.destructive
                } else {
                    p.muted_fg
                });
                if !destructive {
                    icon_el = icon_el.opacity(0.8);
                }
                // `[&>svg]:-mx-0.5`.
                r = r.child(icon_el.mx(-2.0));
            }
            r = r.child(
                text(self.label.clone())
                    .font(if ghost {
                        type_scale::XS_MEDIUM
                    } else {
                        type_scale::SM
                    })
                    .color(fg)
                    .min_w(0.0)
                    .truncate(),
            );
        }

        // `MenuRadioItemIndicator`, `MenuShortcut` and `MenuItemDetail` sit at the row's end.
        if self.radio_indicator {
            r = r.child(spacer()).child(icon(&CHECK, 14.0).color(p.fg));
        }
        let mut trailing = Vec::new();
        if let Some(s) = &self.shortcut {
            trailing.push(menu_shortcut(p, s.clone()));
        }
        if let Some(d) = &self.detail {
            trailing.push(menu_item_detail(p, d.clone()));
        }
        if !trailing.is_empty() {
            r = r.child(spacer());
            for t in trailing {
                r = r.child(t);
            }
        }

        if let Some(sub) = self.submenu {
            let sub_key = format!("{key}-sub");
            let surface_key = format!("{sub_key}-menu");
            r = r
                .child(spacer())
                .child(
                    icon(&CHEVRON_RIGHT, 16.0)
                        .color(p.muted_fg)
                        .opacity(0.8)
                        .mirror_in_rtl()
                        .mr(-2.0),
                )
                .expanded(sub.open)
                .has_popup(HasPopup::Menu)
                .controls(surface_key.clone());
            if sub.open {
                r = r.fill(accent(p));
            }
            if !self.disabled
                && let Some(toggle) = &sub.toggle {
                    let hover = toggle.clone();
                    let keys = toggle.clone();
                    let open_key = surface_key;
                    let click = toggle.clone();
                    r = r
                        .hover_delays(Duration::from_millis(200), Duration::ZERO)
                        .on_hover_change(move |s: &mut S, inside: bool, _: &mut Tx| {
                            if inside {
                                hover(s, true);
                            }
                        })
                        .on_press_tx(move |s: &mut S, _: &mut Tx| click(s, true))
                        .on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                            if !plain(ev)
                                || !(ev.key == Key::Right
                                    || ev.key == Key::Enter
                                    || ev.key == Key::Text(" ".into()))
                            {
                                return false;
                            }
                            keys(s, true);
                            tx.focus_when_shown(open_key.clone(), true);
                            true
                        });
            }
            if sub.open {
                let mut deeper = Vec::new();
                let mut surface = build_surface(p, &sub_key, sub.entries, SurfaceOpts {
                    width: MenuWidth::Default, min_width: 160.0, label: None,
                }, close, &mut deeper);
                if let Some(toggle) = &sub.toggle {
                    let keys = toggle.clone();
                    let escape = toggle.clone();
                    let row_key = key.clone();
                    let escape_key = key.clone();
                    surface = surface
                        .on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                            if !plain(ev) || !(ev.key == Key::Left || ev.key == Key::Escape) {
                                return false;
                            }
                            keys(s, false);
                            tx.focus(row_key.clone(), true);
                            true
                        })
                        .on_escape(move |s: &mut S, tx: &mut Tx| {
                            escape(s, false);
                            tx.focus(escape_key.clone(), true);
                        });
                }
                submenus.push(
                    surface
                        .focus_return(key.clone())
                        .anchored_fit(key, Side::Right, Align::Start, 0.0)
                        .anchored_round(),
                );
            }
        }

        if self.disabled {
            return r.opacity(0.64).focusable(false).disabled(true);
        }
        r = r.focusable(true);
        if has_submenu {
            return r;
        }
        let close = if self.close_on_select.unwrap_or(self.kind == Kind::Plain) {
            close.clone()
        } else {
            None
        };
        let select = self.select;
        if select.is_some() || close.is_some() {
            r = r.press_on_return().on_press_tx(move |s: &mut S, tx: &mut Tx| {
                if let Some(f) = &select {
                    f(s, tx);
                }
                if let Some(f) = &close {
                    f(s, tx);
                }
            });
        }
        r
    }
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
    /// Any prebuilt row, such as [`menu_search_input`].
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

struct SurfaceOpts {
    width: MenuWidth,
    min_width: f32,
    label: Option<String>,
}

fn build_surface<S: 'static>(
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
        .fill(p.popover)
        // `border: 1px solid color-mix(in srgb, var(--contrast-foreground) 10%, transparent)`
        .border(1.0, over(p.popover, p.fg, 0.10))
        .border_layout()
        .box_shadow(menu_shadow());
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

fn plain(ev: &KeyEvent) -> bool {
    ev.mods == Mods::default()
}

/// `data-highlighted:bg-accent` painted on the popover: light `--accent` is zinc-100, dark is
/// white at 4%, so flatten the foreground 4% onto the popover as Chromium paints it.
fn accent(p: &Palette) -> Color {
    over(p.popover, p.fg, 0.04)
}

/// The menu's `0 16px 40px -18px rgb(0 0 0 / 55%)` (dark: 18 44 -18 / 80%).
fn menu_shadow() -> Shadow {
    Shadow {
        x: 0.0,
        y: 16.0,
        blur: 40.0,
        spread: -18.0,
        color: Color::BLACK.alpha(0.55),
        inset: false,
    }
}

/// A `MenuSeparator`: `mx-2 my-1 h-px bg-border` (see the `--input` note at the top).
pub fn menu_separator(p: &Palette) -> El {
    el()
        .h(1.0)
        .mx(8.0)
        .my(4.0)
        .fill(p.input)
        .role("separator")
        .a11y_hidden()
}

/// A `MenuGroupLabel`: `px-2 py-1.5 font-medium text-muted-foreground text-xs`, 32 pt in when
/// `inset`.
pub fn menu_group_label(p: &Palette, label: impl Into<String>, inset: bool) -> El {
    let mut r = row().center_y().px(8.0).py(6.0);
    if inset {
        r = r.pl(32.0);
    }
    r.child(
        text(label)
            .font(type_scale::XS_MEDIUM)
            .color(p.muted_fg)
            .truncate(),
    )
}

/// A `MenuShortcut`: `ms-auto font-medium text-secondary-label text-xs tracking-widest`.
pub fn menu_shortcut(p: &Palette, shortcut: impl Into<String>) -> El {
    text(shortcut)
        .font(type_scale::XS_MEDIUM.tracking(1.2))
        .color(p.muted_fg)
}

/// A `MenuItemDetail`: `ms-auto shrink-0 ps-4 text-secondary-label tabular-nums`.
pub fn menu_item_detail(p: &Palette, detail: impl Into<String>) -> El {
    text(detail)
        .font(type_scale::SM.features("'tnum' 1"))
        .color(p.muted_fg)
        .pl(16.0)
}

/// `MenuSearchInput`'s frame around a caller's field: `px-2 pt-1.5 pb-1`, a 1 px bottom border,
/// and a 16 pt muted search icon 20 pt before the field's text.
pub fn menu_search_input(p: &Palette, field: El) -> El {
    row().w_full().px(8.0).pt(6.0).pb(4.0).child(
        row()
            .w_full()
            .pb(6.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], p.input)
            .border_layout()
            .child(
                row().w_full().h(26.0).pl(20.0).center_y().child(field).child(
                    icon(&SEARCH, 16.0)
                        .absolute(0.0, 6.0)
                        .color(p.muted_fg)
                        .opacity(0.55)
                        .a11y_hidden(),
                ),
            ),
    )
}

/// `MenuCheckboxItem variant="switch"`'s trailing track: 22 x 14, `--primary` when on and
/// `--input` when off, with a 12 pt thumb on `--background`.
fn switch_track(p: &Palette, on: bool) -> El {
    let thumb = el()
        .size(12.0, 12.0)
        .radius(6.0)
        .fill(p.bg)
        .box_shadow(Shadow {
            x: 0.0,
            y: 1.0,
            blur: 2.0,
            spread: 0.0,
            color: Color::BLACK.alpha(0.05),
            inset: false,
        });
    let mut track = el()
        .w(22.0)
        .h(14.0)
        .padding(1.0)
        .radius(7.0)
        .fill(if on { p.primary } else { p.input })
        .a11y_hidden();
    if on {
        track = track.child(spacer()).child(thumb);
    } else {
        track = track.child(thumb);
    }
    track
}

type StoryItem = MenuItem<()>;
type StoryEntry = MenuEntry<()>;

fn item(label: &str) -> StoryItem {
    MenuItem::new(label)
}

fn story_trigger(p: &Palette, label: &str) -> El {
    row().role("button").label(label).focusable(true).h(28.0).px(8.0).gap(6.0)
        .center_y().radius(6.0).hover_fill(p.accent)
        .child(text(label).font(type_scale::XS_MEDIUM).color(p.fg))
        .child(icon(&CHEVRON_DOWN, 14.0).color(p.muted_fg).opacity(0.8))
}

/// The gallery story: an open checkbox/radio/switch menu with the search field, a thread-actions
/// menu with icons, shortcuts, a disabled row, a submenu trigger and a destructive row, and a
/// compact menu with a detail, ghost, icon-check and touch rows.
pub fn story(p: &Palette) -> El {
    let views = Menu::<()>::new("gallery-menu-view")
        .trigger(story_trigger(p, "Appearance")).open(true).align(Align::Start).min_width(200.0)
        .custom(menu_search_input(p, text("Filter actions…").font(type_scale::SM).color(p.muted_fg)))
        .group_label("Theme")
        .item(item("System").radio(true).radio_indicator(true))
        .item(item("Light").radio(false))
        .item(item("Dark").radio(false))
        .separator()
        .item(item("Show timestamps").checkbox(true))
        .item(item("Play sounds").checkbox(true).checkbox_variant(CheckboxVariant::Switch))
        .build(p);

    let thread = Menu::<()>::new("gallery-menu-thread")
        .trigger(story_trigger(p, "Thread")).open(true).align(Align::Start).min_width(200.0)
        .item(item("Rename").icon(&PENCIL).shortcut("⌘R"))
        .item(item("Duplicate").icon(&COPY).shortcut("⌘D"))
        .item(item("Archive").icon(&ARCHIVE).disabled(true))
        .separator()
        .group_label("Move to project")
        .item(item("Apollo").submenu(vec![
            StoryEntry::Item(item("Apollo").radio(true).radio_indicator(true)),
            StoryEntry::Item(item("Borealis").radio(false)),
            StoryEntry::Item(item("Cassini").radio(false)),
        ], false))
        .separator()
        .item(item("Always on top").inset(true))
        .item(item("Delete thread").icon(&TRASH).shortcut("⌫").variant(ItemVariant::Destructive))
        .build(p);

    let actions = Menu::<()>::new("gallery-menu-actions")
        .trigger(story_trigger(p, "Actions")).open(true).align(Align::Start).min_width(200.0)
        .item(item("Open in editor").shortcut("⌘O"))
        .item(item("Copy link").detail("Just now"))
        .item(item("Compact rows").checkbox(true).checkbox_variant(CheckboxVariant::Icon))
        .item(item("Show previews").checkbox(false).checkbox_variant(CheckboxVariant::Icon))
        .separator()
        .group_label_inset("On this device")
        .item(item("Customize…").variant(ItemVariant::Ghost))
        .item(item("Touch row").density(ItemDensity::Touch).detail("40 pt"))
        .build(p);

    // Three anchored popups share a row of triggers; the tall box keeps the gallery's following
    // sections below the open menus without clipping them.
    row().w_full().h(310.0).gap(16.0).items_start()
        .child(col().w(200.0).child(views))
        .child(col().w(200.0).child(thread))
        .child(col().w(200.0).child(actions))
}

// Lucide `chevron-down`, the menu trigger affordance.
static CHEVRON_DOWN: Icon = Icon { name: "menu-chevron-down", view: 24.0, body: r#"<path d="m6 9 6 6 6-6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"# };

// The check mark `MenuCheckboxItem` and `MenuRadioItemIndicator` draw (strokeWidth 1.75).
static CHECK: Icon = Icon { name: "menu-check", view: 24.0, body: r#"<path d="M5.252 12.7 10.2 18.63 18.748 5.37" stroke="currentColor" stroke-width="1.75" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"# };

// Lucide `chevron-right`, a submenu trigger's affordance.
static CHEVRON_RIGHT: Icon = Icon { name: "menu-chevron-right", view: 24.0, body: r#"<path d="m9 18 6-6-6-6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"# };

// Lucide `search`, the search field's mark.
static SEARCH: Icon = Icon { name: "menu-search", view: 24.0, body: r#"<circle cx="11" cy="11" r="8" stroke="currentColor" stroke-width="2" fill="none"/><path d="m21 21-4.3-4.3" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/>"# };

// Lucide `pencil`, `copy`, `archive` and `trash`, the story's leading icons.
static PENCIL: Icon = Icon { name: "menu-story-pencil", view: 24.0, body: r#"<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="m15 5 4 4" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/>"# };

static COPY: Icon = Icon { name: "menu-story-copy", view: 24.0, body: r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/>"# };

static ARCHIVE: Icon = Icon { name: "menu-story-archive", view: 24.0, body: r#"<rect width="20" height="5" x="2" y="3" rx="1" stroke="currentColor" stroke-width="2" fill="none"/><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/><path d="M10 12h4" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/>"# };

static TRASH: Icon = Icon { name: "menu-story-trash", view: 24.0, body: r#"<path d="M3 6h18" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round"/>"# };
