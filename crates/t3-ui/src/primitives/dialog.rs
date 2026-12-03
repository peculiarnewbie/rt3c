//! Ported from upstream `apps/web/src/components/ui/dialog.tsx`,
//! `apps/web/src/components/ui/alert-dialog.tsx` and
//! `apps/web/src/components/ui/dialog-styles.ts` (T3 Code 23edd5bf83).
//!
//! A dialog is a centred popup over a dimmed, blurred window. [`layer`] (and
//! [`alert_layer`]) mounts the whole surface as one modal: focus stays inside the popup,
//! Escape dismisses it, a press on the backdrop dismisses it, and focus returns to
//! whatever opened it. Build the body from [`header`], [`title`], [`description`],
//! [`panel`] and [`footer`] (or their `alert_*` twins) and pass it in. [`popup`] draws
//! the same box without the modal or backdrop, for the `ui-gallery` story.
//!
//! The desktop popup is `max-w-lg` (512 px) wide, `rounded-2xl` (16 px), with the
//! `dialog-glass` surface: `background` at 80% over a 12 px backdrop blur, a 1 px
//! border, and upstream's 24/64 px drop shadow. The media variant has no chrome of
//! its own, just the content over a black 75% backdrop.

use crate::palette::over;
use crate::{Palette, type_scale};
use rune::{Color, El, Icon, ScrollSpec, Shadow, col, el, icon, row, text};
use std::rc::Rc;

/// Upstream `max-w-lg`: 32 rem.
pub const MAX_WIDTH: f32 = 512.0;
/// Upstream `rounded-2xl`: `--radius` (8 px) + 8 px.
pub const RADIUS: f32 = 16.0;
/// Upstream `p-6`.
const PAD: f32 = 24.0;
/// Upstream `gap-2`.
const GAP: f32 = 8.0;

/// `DialogPopup`'s `variant`, from `dialog.tsx`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogVariant {
    /// `DIALOG_POPUP_CLASS`: `dialog-glass`, rounded, bordered, at most `max-w-lg`.
    #[default]
    Default,
    /// `DIALOG_MEDIA_POPUP_CLASS`: transparent, borderless, shadowless, sized by content.
    Media,
}

/// `DialogFooter` / `AlertDialogFooter`'s `variant`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FooterVariant {
    /// `border-t bg-muted/72 py-4`.
    #[default]
    Default,
    /// No border or muted fill. The dialog footer keeps `py-4`; the alert footer `pb-6`.
    Bare,
}

/// The white-on-black `X` from lucide-react, which upstream's close button draws.
static CLOSE_ICON: Icon = Icon {
    name: "dialog-close",
    view: 24.0,
    body: r#"<path d="M18 6 6 18M6 6l12 12" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Which piece of the dialog CSS `:has()` rules apply: upstream pads the header's
/// bottom and the panel's top/bottom when their siblings are present.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelSpacing {
    /// A [`header`] sits above: `pb-3` on the header, `pt-1` on the panel.
    pub below_header: bool,
    /// A borderless [`footer`] sits below: `pb-1` on the panel.
    pub above_bare_footer: bool,
}

impl PanelSpacing {
    pub const NONE: Self = Self { below_header: false, above_bare_footer: false };
    pub const BELOW_HEADER: Self = Self { below_header: true, above_bare_footer: false };
    pub const BETWEEN_BOTH: Self = Self { below_header: true, above_bare_footer: true };
}

/// What [`popup`], [`layer`] and friends need besides the palette: a stable element
/// key (features may mount more than one dialog), the accessible name, and the
/// `DialogPopup` options from `dialog.tsx`.
#[derive(Clone, Debug)]
pub struct DialogOptions {
    /// Root key; child elements use it as a prefix.
    pub key: String,
    /// The popup's accessible name, normally its title.
    pub label: String,
    pub variant: DialogVariant,
    /// `max-w-lg` by default; `None` sizes to the content (media).
    pub max_width: Option<f32>,
    /// An optional ceiling for the popup. Panels scroll inside it; features with a
    /// bounded window pass its height so a long dialog does not overflow.
    pub max_height: Option<f32>,
    pub show_close_button: bool,
}

impl Default for DialogOptions {
    fn default() -> Self {
        Self {
            key: "dialog".to_owned(),
            label: "Dialog".to_owned(),
            variant: DialogVariant::Default,
            max_width: Some(MAX_WIDTH),
            max_height: None,
            show_close_button: true,
        }
    }
}

impl DialogOptions {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self { key: key.into(), label: label.into(), ..Self::default() }
    }

    pub fn variant(mut self, variant: DialogVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = Some(width);
        self
    }

    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    pub fn show_close_button(mut self, show: bool) -> Self {
        self.show_close_button = show;
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Dialog,
    Alert,
}

impl Kind {
    fn role(self) -> &'static str {
        match self {
            Self::Dialog => "dialog",
            Self::Alert => "alertdialog",
        }
    }
}

/// The popup box alone, without the backdrop or modal wiring: `DialogPopup` /
/// `AlertDialogPopup`'s chrome. The close button is drawn but inert; use [`layer`]
/// for a dialog a person can close.
pub fn popup(p: &Palette, options: &DialogOptions, content: El) -> El {
    let close = options
        .show_close_button
        .then(|| close_button(p, format!("{}/close", options.key)));
    surface(p, options, Kind::Dialog, content, close)
}

/// The alert dialog box alone, like [`popup`] but with `role="alertdialog"` and no
/// close button (upstream `AlertDialogPopup` has none).
pub fn alert_popup(p: &Palette, options: &DialogOptions, content: El) -> El {
    surface(p, options, Kind::Alert, content, None)
}

/// The popup plus its backdrop and centring layer, as one modal. `dismiss` runs on
/// Escape, on a press on the backdrop, and on the close button in the corner.
pub fn layer<S: 'static>(
    p: &Palette,
    options: &DialogOptions,
    dismiss: impl Fn(&mut S) + 'static,
    content: El,
) -> El {
    modal_layer(p, options, Kind::Dialog, Rc::new(dismiss), content)
}

/// [`layer`] with upstream `AlertDialogPopup`: no close button, `role="alertdialog"`,
/// and Escape/backdrop dismissal through `dismiss`.
pub fn alert_layer<S: 'static>(
    p: &Palette,
    options: &DialogOptions,
    dismiss: impl Fn(&mut S) + 'static,
    content: El,
) -> El {
    modal_layer(p, options, Kind::Alert, Rc::new(dismiss), content)
}

fn modal_layer<S: 'static>(
    p: &Palette,
    options: &DialogOptions,
    kind: Kind,
    dismiss: Rc<dyn Fn(&mut S)>,
    content: El,
) -> El {
    let close = (kind == Kind::Dialog && options.show_close_button).then(|| {
        let dismiss = dismiss.clone();
        close_button(p, format!("{}/close", options.key))
            .on_press(move |s: &mut S| dismiss(s))
    });
    let mut popup = surface(p, options, kind, content, close);
    let modal_dismiss = dismiss.clone();
    popup = popup.modal(true, move |s: &mut S| modal_dismiss(s));
    layer_root(p, options, popup)
}

/// The popup's box. `close` is appended last so it paints above the content and lands
/// after it in Tab order, as upstream's `DialogPrimitive.Close` does.
fn surface(
    p: &Palette,
    options: &DialogOptions,
    kind: Kind,
    content: El,
    close: Option<El>,
) -> El {
    let mut popup = col()
        .key(options.key.clone())
        .role(kind.role())
        .label(options.label.clone())
        .min_w(0.0)
        .min_h(0.0)
        .shrink()
        .transition(rune::Transition::scale(0.98));
    popup = match options.variant {
        DialogVariant::Default => {
            let mut boxed = popup
                .w_full()
                // `dialog-glass border`: an 80% background tinted glass over the blurred
                // window, upstream's flat 1 px border and its `0 24px 64px -24px` shadow.
                // TODO(t3-ui): the dark variant's `0 24px 72px -20px black/90` and
                // `inset 0 1px white/4%`; Palette has no light/dark flag to pick them.
                .fill(p.bg.alpha(0.80))
                .backdrop_blur(12.0)
                .border(1.0, p.border)
                .border_layout()
                .radius(RADIUS)
                .clip_rounded(RADIUS)
                .box_shadow(Shadow {
                    y: 24.0,
                    blur: 64.0,
                    spread: -24.0,
                    color: Color::BLACK.alpha(0.65),
                    ..Shadow::default()
                })
                .box_shadow(Shadow {
                    y: 1.0,
                    color: Color::WHITE.alpha(0.04),
                    inset: true,
                    ..Shadow::default()
                });
            if let Some(width) = options.max_width {
                boxed = boxed.max_w(width);
            }
            boxed
        }
        DialogVariant::Media => {
            // `max-h-[92vh] w-auto max-w-[92vw] overflow-visible rounded-none border
            // border-transparent bg-transparent p-0 shadow-none`. The window-sized caps
            // belong to layer_root.
            popup.w_fit()
        }
    };
    if let Some(height) = options.max_height {
        popup = popup.max_h(height);
    }
    popup = popup.child(content);
    if let Some(close) = close {
        popup = popup.child(close.pin(None, Some(8.0), Some(8.0), None));
    }
    popup
}

/// Backdrop + centring viewport. The popup is already the modal; this wrapper only
/// positions it in the window and dims what is behind.
fn layer_root(p: &Palette, options: &DialogOptions, popup: El) -> El {
    let media = options.variant == DialogVariant::Media;
    let scrim = el()
        .key(format!("{}/backdrop", options.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(if media {
            // `DIALOG_MEDIA_BACKDROP_CLASS`: `bg-black/75 backdrop-blur-none`.
            // TODO(t3-ui): a `dialog-media-backdrop` token; black is not in Palette.
            Color::BLACK.alpha(0.75)
        } else {
            // `dialog-backdrop`: `background` at 60% (64% dark) behind a 4 px blur.
            p.bg.alpha(0.62)
        });
    let scrim = if media { scrim } else { scrim.backdrop_blur(4.0) };

    let viewport = if media {
        // `grid-rows-1 place-items-center px-4 pb-6
        // pt-[calc(--media-dialog-titlebar-height,0px)+1.5rem]`.
        // TODO(t3-ui): the native titlebar height; a desktop window has none.
        col()
            .key(format!("{}/viewport", options.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .px(16.0)
            .pt(24.0)
            .pb(24.0)
            .center()
    } else {
        // `p-4 grid place-items-center`.
        col()
            .key(format!("{}/viewport", options.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .padding(16.0)
            .center()
    };

    el()
        .key(format!("{}/layer", options.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .w_full()
        .h_full()
        .child(scrim)
        .child(viewport.child(popup))
}

/// `DialogHeader`: `flex flex-col gap-2 p-6`, with `pb-3` when a [`panel`] follows.
pub fn header(key: impl Into<String>, above_panel: bool) -> El {
    let header = col().key(key).gap(GAP).padding(PAD);
    if above_panel { header.pb(12.0) } else { header }
}

/// `AlertDialogHeader`: the same box at desktop widths (`sm:text-left`), with
/// `min-h-0` so a tall description can scroll.
pub fn alert_header(key: impl Into<String>) -> El {
    col().key(key).gap(GAP).padding(PAD).min_h(0.0)
}

/// `DialogTitle` / `AlertDialogTitle`: `wrap-anywhere font-semibold text-xl` (20 px).
/// TODO(t3-ui): a text-xl (20 px) semibold style; `TITLE` is the closest (14 px, 600).
pub fn title(p: &Palette, label: impl Into<String>) -> El {
    text(label)
        .font(type_scale::TITLE)
        .color(p.fg)
        .wrap_anywhere()
}

/// `DialogDescription`: `text-muted-foreground text-sm`.
pub fn description(p: &Palette, label: impl Into<String>) -> El {
    text(label)
        .font(type_scale::SM)
        .color(p.muted_fg)
        .wrap_anywhere()
}

/// `AlertDialogDescription`: muted `text-sm` that wraps anywhere and scrolls once it
/// passes `min(24rem, 60dvh)`.
pub fn alert_description(key: impl Into<String>, p: &Palette, label: impl Into<String>) -> El {
    col()
        .key(key)
        .max_h(384.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(
            text(label)
                .font(type_scale::SM)
                .color(p.muted_fg)
                .wrap_anywhere()
                .selectable(true),
        )
}

/// `DialogPanel`: the body between header and footer, scrolled when it outgrows the
/// popup. Its `space-y-4 p-6` content is padded per [`PanelSpacing`]'s `:has()` rules.
pub fn panel(
    key: impl Into<String>,
    spacing: PanelSpacing,
    children: impl IntoIterator<Item = El>,
) -> El {
    let mut inner = col().padding(PAD).gap(16.0);
    if spacing.below_header {
        inner = inner.pt(4.0);
    }
    if spacing.above_bare_footer {
        inner = inner.pb(4.0);
    }
    let inner = children_into(inner, children);
    col()
        .key(key)
        .min_h(0.0)
        .shrink()
        .scroll(ScrollSpec::default())
        // `ScrollArea scrollFade`: a 1.5 rem fade on whichever edge has content under it.
        .scroll_edge_fade(24.0)
        .child(inner)
}

/// `DialogFooter`: a right-aligned row, `gap-2 px-6`, `py-4`; by default with a top
/// border and `bg-muted/72`, and bottom corners one pixel inside the popup's radius.
pub fn footer(
    key: impl Into<String>,
    p: &Palette,
    variant: FooterVariant,
    children: impl IntoIterator<Item = El>,
) -> El {
    footer_for(key, p, variant, Kind::Dialog, children)
}

/// `AlertDialogFooter`: like [`footer`], but the bare variant is `pb-6` with no top
/// padding (`DialogFooter`'s bare is `py-4`).
pub fn alert_footer(
    key: impl Into<String>,
    p: &Palette,
    variant: FooterVariant,
    children: impl IntoIterator<Item = El>,
) -> El {
    footer_for(key, p, variant, Kind::Alert, children)
}

fn footer_for(
    key: impl Into<String>,
    p: &Palette,
    variant: FooterVariant,
    kind: Kind,
    children: impl IntoIterator<Item = El>,
) -> El {
    let mut footer = row()
        .key(key)
        .w_full()
        .px(PAD)
        .gap(GAP)
        .flex_wrap()
        .justify_end()
        .items_center()
        .corners([0.0, 0.0, RADIUS - 1.0, RADIUS - 1.0]);
    footer = match (variant, kind) {
        (FooterVariant::Default, _) => footer
            .py(16.0)
            .fill(over(p.bg, p.muted, 0.72))
            .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
            .border_layout(),
        (FooterVariant::Bare, Kind::Alert) => footer.pb(24.0),
        (FooterVariant::Bare, Kind::Dialog) => footer.py(16.0),
    };
    children_into(footer, children)
}

/// `DialogAction` / `AlertDialogAction`: a [`Button`](super::button) that a fresh
/// modal focuses first, like Base UI's `[data-slot="dialog-action"]` initial focus.
/// Build Cancel (or a destructive confirm, which upstream's type excludes from
/// `DialogAction`) with [`button`](super::button) instead.
pub fn action(p: &Palette, label: impl Into<String>, variant: super::ButtonVariant) -> El {
    super::button(p, label, variant).autofocus()
}

/// The corner close control: ghost `Button size="icon"`, `absolute end-2 top-2`, X
/// icon 16 px in the muted colour, `aria-label="Close"`.
pub fn close_button(p: &Palette, key: impl Into<String>) -> El {
    el()
        .key(key)
        .role("button")
        .label("Close")
        .focusable(true)
        .size(32.0, 32.0)
        .center()
        .radius(8.0)
        .hover(p.accent)
        .press(p.accent)
        .child(icon(&CLOSE_ICON, 16.0).color(p.muted_fg))
}

fn children_into(mut parent: El, children: impl IntoIterator<Item = El>) -> El {
    for child in children {
        parent = parent.child(child);
    }
    parent
}

/// Every dialog variant over a mock window: the default popup with a panel and the
/// bordered footer, the bare footer, an alert dialog, and the media variant. The
/// backdrop is drawn exactly as [`layer`] draws it; the stories deliberately omit
/// the modal so the whole gallery stays scrollable.
pub fn story(p: &Palette) -> El {
    use super::ButtonVariant;

    let commit = {
        let body = col()
            .child(
                header("dialog-story/commit/header", true)
                    .child(title(p, "Commit changes"))
                    .child(description(
                        p,
                        "Review the staged changes before committing to main.",
                    )),
            )
            .child(
                panel(
                    "dialog-story/commit/panel",
                    PanelSpacing::BELOW_HEADER,
                    [
                        text("3 files changed")
                            .font(type_scale::SM)
                            .color(p.fg),
                        text("src/app.ts, src/styles.css, README.md")
                            .font(type_scale::SM)
                            .color(p.muted_fg)
                            .wrap_anywhere(),
                    ],
                ),
            )
            .child(
                footer(
                    "dialog-story/commit/footer",
                    p,
                    FooterVariant::Default,
                    [
                        super::button(p, "Cancel", ButtonVariant::Secondary)
                            .key("dialog-story/commit/cancel"),
                        action(p, "Commit", ButtonVariant::Default)
                            .key("dialog-story/commit/confirm"),
                    ],
                ),
            );
        popup(
            p,
            &DialogOptions::new("dialog-story/commit", "Commit changes"),
            body,
        )
    };

    let add_project = {
        let body = col()
            .child(
                header("dialog-story/add/header", true)
                    .child(title(p, "Add project"))
                    .child(description(
                        p,
                        "Choose a folder to add to this machine.",
                    )),
            )
            .child(
                panel(
                    "dialog-story/add/panel",
                    PanelSpacing::BETWEEN_BOTH,
                    [
                        text("~/code/t3-code")
                            .font(type_scale::SM)
                            .color(p.fg),
                        text("The folder is cloned into the selected machine's home directory.")
                            .font(type_scale::SM)
                            .color(p.muted_fg)
                            .wrap_anywhere(),
                    ],
                ),
            )
            .child(
                footer(
                    "dialog-story/add/footer",
                    p,
                    FooterVariant::Bare,
                    [
                        super::button(p, "Cancel", ButtonVariant::Secondary)
                            .key("dialog-story/add/cancel"),
                        action(p, "Add project", ButtonVariant::Default)
                            .key("dialog-story/add/confirm"),
                    ],
                ),
            );
        popup(
            p,
            &DialogOptions::new("dialog-story/add", "Add project"),
            body,
        )
    };

    let delete_thread = {
        let body = col()
            .child(
                alert_header("dialog-story/delete/header")
                    .child(title(p, "Delete thread?"))
                    .child(alert_description(
                        "dialog-story/delete/description",
                        p,
                        "This thread and its messages will be removed from this device. This cannot be undone.",
                    )),
            )
            .child(
                alert_footer(
                    "dialog-story/delete/footer",
                    p,
                    FooterVariant::Default,
                    [
                        super::button(p, "Cancel", ButtonVariant::Secondary)
                            .key("dialog-story/delete/cancel"),
                        super::button(p, "Delete", ButtonVariant::Destructive)
                            .key("dialog-story/delete/confirm"),
                    ],
                ),
            );
        alert_popup(
            p,
            &DialogOptions::new("dialog-story/delete", "Delete thread?"),
            body,
        )
    };

    let media = {
        let content = el()
            .w(400.0)
            .h(220.0)
            .radius(8.0)
            .clip_rounded(8.0)
            // The picture's own surface, so the placeholder reads on black and on white.
            .fill(p.message)
            .center()
            .child(text("Image preview").font(type_scale::SM).color(p.muted_fg));
        let options = DialogOptions::new("dialog-story/media", "Image preview")
            .variant(DialogVariant::Media)
            .show_close_button(false);
        popup(p, &options, content)
    };

    col()
        .gap(16.0)
        .child(stage(p, "Default · max-w-lg, panel, bordered footer", false, commit))
        .child(stage(p, "Default · bare footer", false, add_project))
        .child(stage(p, "Alert dialog", false, delete_thread))
        .child(stage(p, "Media", true, media))
}

/// A bounded mock window for the gallery: a dimmed app behind the same backdrop the
/// modal uses, with `popup` centred over it.
fn stage(p: &Palette, caption: &str, media: bool, popup: El) -> El {
    let scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(if media { Color::BLACK.alpha(0.75) } else { p.bg.alpha(0.62) });
    let scrim = if media { scrim } else { scrim.backdrop_blur(4.0) };
    let viewport = if media {
        col().w_full().px(16.0).pt(24.0).pb(24.0).center()
    } else {
        col().w_full().padding(16.0).center()
    };
    col().gap(GAP).child(
        text(caption)
            .font(type_scale::XS)
            .color(p.muted_fg),
    )
    .child(
        el()
            .key(format!("dialog-story/stage/{caption}"))
            .w_full()
            .radius(12.0)
            .clip_rounded(12.0)
            .child(mock_app(p))
            .child(scrim)
            .child(viewport.child(popup)),
    )
}

/// A quiet chat-shaped backdrop, so the scrim and glass have something to dim and blur.
fn mock_app(p: &Palette) -> El {
    col()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .padding(16.0)
        .gap(12.0)
        .fill(p.bg)
        .child(
            row()
                .gap(GAP)
                .center_y()
                .child(el().size(22.0, 22.0).radius(11.0).fill(p.accent))
                .child(
                    col()
                        .gap(6.0)
                        .child(el().w(120.0).h(8.0).radius(4.0).fill(p.accent))
                        .child(el().w(180.0).h(6.0).radius(3.0).fill(p.muted)),
                ),
        )
        .child(el().w(300.0).h(12.0).radius(6.0).fill(p.muted))
        .child(el().w(220.0).h(12.0).radius(6.0).fill(p.muted))
        .child(rune::spacer())
        .child(
            el()
                .w_full()
                .h(34.0)
                .radius(8.0)
                .fill(p.accent)
                .border(1.0, p.border),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};

    struct App {
        open: bool,
    }

    fn view(s: &App, _: &mut Cx<App>) -> El {
        let p = crate::palette(true);
        let mut root = col().key("root").w_full().h_full().fill(p.bg).child(
            el()
                .key("outside")
                .role("button")
                .label("Outside")
                .focusable(true)
                .size(80.0, 32.0)
                .center()
                .child(text("Outside").font(type_scale::SM).color(p.fg)),
        );
        if s.open {
            let body = col()
                .child(
                    header("dialog-test/header", false)
                        .child(title(&p, "Delete thread?"))
                        .child(description(&p, "This cannot be undone.")),
                )
                .child(footer(
                    "dialog-test/footer",
                    &p,
                    FooterVariant::Default,
                    [
                        super::super::button(&p, "Cancel", super::super::ButtonVariant::Secondary)
                            .key("dialog-test/cancel"),
                        action(&p, "Delete", super::super::ButtonVariant::Destructive)
                            .key("dialog-test/confirm"),
                    ],
                ));
            root = root.child(layer(
                &p,
                &DialogOptions::new("dialog-test", "Delete thread?"),
                |s: &mut App| s.open = false,
                body,
            ));
        }
        root
    }

    fn settle(rt: &mut Runtime<App>) {
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
    }

    fn press(rt: &mut Runtime<App>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
    }

    fn focused(rt: &Runtime<App>) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|e| e.focused)
            .and_then(|e| e.key)
    }

    #[test]
    fn modal_traps_focus_and_closes_on_escape() {
        let mut rt = Runtime::new(
            App { open: true },
            view,
            (700.0, 500.0),
            Env::new(true, 1.0),
        );
        settle(&mut rt);
        assert_eq!(focused(&rt).as_deref(), Some("dialog-test/confirm"));

        for _ in 0..4 {
            press(&mut rt, Key::Tab);
            let key = focused(&rt).expect("a dialog control keeps focus");
            assert!(key.starts_with("dialog-test/"), "focus escaped to {key}");
        }

        press(&mut rt, Key::Escape);
        assert!(!rt.state.open, "Escape dismisses the dialog");
    }

    #[test]
    fn backdrop_press_and_close_button_dismiss() {
        let mut rt = Runtime::new(
            App { open: true },
            view,
            (700.0, 500.0),
            Env::new(true, 1.0),
        );
        settle(&mut rt);
        rt.pointer_down(4.0, 4.0);
        rt.pointer_up(4.0, 4.0);
        settle(&mut rt);
        assert!(!rt.state.open, "a press on the backdrop dismisses the dialog");

        rt.update(|s, _| s.open = true);
        settle(&mut rt);
        let close = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("dialog-test/close"))
            .expect("close button");
        let (x, y) = (close.rect[0] + close.rect[2] / 2.0, close.rect[1] + close.rect[3] / 2.0);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        assert!(!rt.state.open, "the close button dismisses the dialog");
    }
}

