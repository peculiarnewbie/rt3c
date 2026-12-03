//! The home screen with no thread selected. Ported from upstream at `UPSTREAM`:
//! `apps/web/src/components/NoActiveThreadState.tsx` and
//! `apps/web/src/components/NoProjectsHero.tsx`.
//!
//! Upstream's `ChatView` swaps in `NoActiveThreadState` when no thread is open; the index route
//! shows `NoProjectsHero` instead when the workspace has no projects. Both fill the main pane:
//! a page header (the hero only draws one in Electron) above an `Empty` state centred in what is
//! left. This feature draws that whole pane in `Region::Timeline`, including the page header
//! upstream keeps inside the two components; it draws nothing on other routes.
//!
//! The web build's branch is ported (`isElectron === false`): the empty-thread header is a 14 pt
//! medium label in muted-foreground at 60%, and the hero has no titlebar strip. rt3c has no
//! Electron signal, and the parity captures are of the web app.
//!
//! The hero's buttons are drawn but do nothing yet: "Add project" would open the command
//! palette's add-project view and "Start without a project" would create a scratch project, and
//! neither has an Intent in `t3-kernel`. The "no scratch folder" branch is not representable
//! either: `Model` carries no server config, so both the second button and the "or start without
//! one" description are drawn, as for the default local server.

mod icons;

use rune::{Color, Cx, El, Shadow, col, icon, row, text};
use t3_kernel::{AppState, Feature, Region, Route, View};
use t3_ui::palette::over;
use t3_ui::primitives::empty::{EmptySize, empty, empty_description, empty_header, empty_title};
use t3_ui::{Palette, palette, type_scale};

pub const FEATURES: &[Feature] = &[Feature {
    id: "no-active-thread",
    region: Region::Timeline,
    order: 10,
    view,
}];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    // A workspace with projects but no thread open.
    ("no-active-thread-default", home),
    // No projects at all: the NoProjectsHero state.
    ("no-active-thread-no-projects", no_projects),
    ("no-active-thread-light", light),
    ("no-active-thread-no-projects-light", no_projects_light),
];

/// `WorkspacePageHeader`'s `--workspace-topbar-height` at the desktop breakpoint.
const PAGE_HEADER_H: f32 = 52.0;
/// `--workspace-gutter` at the desktop breakpoint: `1.25rem`.
const PAGE_GUTTER: f32 = 20.0;
/// `max-w-lg` (32rem) on the wrapper around the empty state.
const PANEL_MAX: f32 = 512.0;
/// `px-8` on that wrapper; its content is what `max-w-none` lets the header use.
const PANEL_INSET: f32 = 32.0;
const HEADER_MAX: f32 = PANEL_MAX - PANEL_INSET * 2.0;
/// `py-12` on the wrapper.
const PANEL_PAD_Y: f32 = 48.0;
/// `sm:h-7` on a `size="sm"` button at the desktop breakpoint.
const BUTTON_H: f32 = 28.0;
/// `gap-2` between the hero's two buttons.
const BUTTON_GAP: f32 = 8.0;

fn view(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    // Upstream draws this only where no thread is open; a thread, settings or the gallery route
    // owns the pane otherwise. `ChatView` itself also hides it in an embedded side panel, which
    // rt3c does not have.
    if s.route != Route::Home {
        return None;
    }
    let p = palette(s.dark);
    Some(if s.model.projects.is_empty() {
        no_projects_hero(&p)
    } else {
        no_active_thread(&p)
    })
}

/// `NoActiveThreadState`: the page header and a default `Empty` asking for a thread.
fn no_active_thread(p: &Palette) -> El {
    col()
        .key("no-active-thread")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(p.bg)
        .child(page_header(p))
        .child(
            empty(EmptySize::Default)
                .key("no-active-thread/empty")
                .child(
                    panel().key("no-active-thread/panel").child(
                        empty_header()
                            .key("no-active-thread/header")
                            .w_full()
                            .max_w(HEADER_MAX)
                            .child(
                                empty_title(p, EmptySize::Default, "Pick a thread to continue")
                                    .key("no-active-thread/title")
                                    .max_w(HEADER_MAX),
                            )
                            .child(
                                empty_description(
                                    p,
                                    EmptySize::Default,
                                    "Select an existing thread or create a new one to get started.",
                                )
                                .key("no-active-thread/description")
                                .max_w(HEADER_MAX),
                            ),
                    ),
                ),
        )
}

/// `WorkspacePageHeader` with `border-b border-border`: the web build's
/// `text-sm font-medium` label at `md:text-muted-foreground/60`.
fn page_header(p: &Palette) -> El {
    row()
        .key("no-active-thread/page-header")
        .w_full()
        .h(PAGE_HEADER_H)
        .pl(PAGE_GUTTER)
        .pr(PAGE_GUTTER)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .child(
            row()
                .key("no-active-thread/page-header/label-row")
                .center_y()
                .gap(8.0)
                .child(
                    text("No active thread")
                        .key("no-active-thread/page-header/label")
                        .font(type_scale::SM_MEDIUM)
                        .color(p.muted_fg)
                        .opacity(0.6),
                ),
        )
}

/// `NoProjectsHero`: a hero `Empty` with the prompt and its two actions. The web build draws no
/// page header (`isElectron ? <WorkspacePageHeader electron /> : null`).
fn no_projects_hero(p: &Palette) -> El {
    empty(EmptySize::Hero)
        .key("no-active-thread")
        .fill(p.bg)
        .child(
            panel().key("no-active-thread/panel").child(
                empty_header()
                    .key("no-active-thread/header")
                    .w_full()
                    .max_w(HEADER_MAX)
                    .child(
                        empty_title(p, EmptySize::Hero, "What should we work on?")
                            .key("no-active-thread/title")
                            .max_w(HEADER_MAX),
                    )
                    .child(
                        empty_description(
                            p,
                            EmptySize::Hero,
                            "Add a project, or start without one.",
                        )
                        .key("no-active-thread/description")
                        .max_w(HEADER_MAX),
                    )
                    .child(
                        row()
                            .key("no-active-thread/actions")
                            .mt(24.0)
                            .center_y()
                            .justify_center()
                            .gap(BUTTON_GAP)
                            .child(action_button(
                                p,
                                "no-active-thread/add-project",
                                "Add project",
                                Tone::Primary,
                                &icons::PLUS,
                            ))
                            .child(action_button(
                                p,
                                "no-active-thread/start-without-project",
                                "Start without a project",
                                Tone::Outline,
                                &icons::MESSAGE_SQUARE_DASHED,
                            )),
                    ),
            ),
        )
}

/// The `w-full max-w-lg px-8 py-12` wrapper both states put around `EmptyHeader`.
fn panel() -> El {
    col()
        .w_full()
        .max_w(PANEL_MAX)
        .px(PANEL_INSET)
        .py(PANEL_PAD_Y)
}

#[derive(Clone, Copy)]
enum Tone {
    /// `variant="default"`.
    Primary,
    /// `variant="outline"`.
    Outline,
}

/// A `Button size="sm"` with an icon. `t3-ui`'s `button` primitive takes a label only, so this
/// repeats its `h-7 px-[calc(--spacing(2.5)-1px)] gap-1.5 rounded-[--control-radius] font-medium
/// sm:text-sm` geometry with the icon's `-mx-0.5` folded into the insets.
fn action_button(p: &Palette, key: &str, label: &str, tone: Tone, mark: &'static rune::Icon) -> El {
    let (fill, border, fg, icon_fg) = match tone {
        Tone::Primary => (p.primary, p.primary, p.primary_fg, p.primary_fg),
        // TODO(t3-ui): an outline Button variant. Upstream's `border-input bg-popover
        // dark:bg-input/32`; the dark surface is flattened onto the page's `secondary`
        // (white/3%) and the light one is `popover`, both with the `input` border.
        Tone::Outline => (
            if is_dark(p) { p.secondary } else { p.popover },
            p.input,
            p.fg,
            p.muted_fg,
        ),
    };
    let mut button = row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(BUTTON_H)
        .pl(7.0)
        .pr(9.0)
        .center_y()
        .gap(4.0)
        .radius(8.0)
        .focus_ring(2.0, -2.0, p.primary)
        .fill(fill)
        .border(1.0, border)
        .child(icon(mark, 16.0).key(format!("{key}/icon")).color(icon_fg))
        .child(
            text(label)
                .key(format!("{key}/label"))
                .font(type_scale::SM_MEDIUM)
                .color(fg),
        );
    button = match tone {
        Tone::Primary => button.box_shadow(Shadow {
            y: 1.0,
            color: over(fill, Color::WHITE, 0.16),
            inset: true,
            ..Shadow::default()
        }),
        // Upstream's `before:` inner edge: black/4% at the top in light, white/6% at the bottom
        // in dark.
        Tone::Outline if is_dark(p) => button.box_shadow(Shadow {
            y: -1.0,
            color: over(fill, Color::WHITE, 0.06),
            inset: true,
            ..Shadow::default()
        }),
        Tone::Outline => button.box_shadow(Shadow {
            y: 1.0,
            color: over(fill, Color::BLACK, 0.04),
            inset: true,
            ..Shadow::default()
        }),
    };
    button
}

/// Whether the palette is the dark theme, read from the card surface both themes define.
fn is_dark(p: &Palette) -> bool {
    p.card.luminance() < 0.5
}

fn home(s: &mut AppState) {
    s.route = Route::Home;
}

fn no_projects(s: &mut AppState) {
    home(s);
    s.model.projects.clear();
    s.model.threads.clear();
    s.model.messages.clear();
}

fn light(s: &mut AppState) {
    home(s);
    s.dark = false;
}

fn no_projects_light(s: &mut AppState) {
    no_projects(s);
    s.dark = false;
}
