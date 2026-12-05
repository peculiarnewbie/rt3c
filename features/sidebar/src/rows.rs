//! One thread in the sidebar: the three-line card (Pinned, Active and Working) and the slim
//! one-line row (Snoozed and Settled). Upstream `apps/web/src/components/sidebar/SidebarThreadRow.tsx`
//! (`variant` "card" and "slim"), `ProjectFavicon.tsx` / `ProjectMonogram.tsx` for the project
//! mark and `chat/ProviderInstanceIcon.tsx` for the provider logo.

use rune::{Color, Current, Drag, El, Icon, Key, Mods, TextStyle, Tx, col, el, icon, row, text};
use t3_kernel::{AppState, Intent, Project, SidebarDropVerb, Thread, ThreadStatus};
use t3_ui::{Palette, palette, type_scale};

use crate::actions::{self, Event};
use crate::drag;
use crate::drag_view;
use crate::layout::{ItemId, Layout, Line, Token, resolve_sidebar_row_lines};
use crate::sections::{Section, settled_at};
use crate::status::{
    StatusIcon, Tone, TopStatus, accessibility_label, compact_time, has_unseen_completion, is_woke,
    row_status, should_recede, snooze_wake_label, top_status,
};
use crate::{rename, row_controls};
use t3_ui::icons;
use t3_ui::project_identity::{project_color_index, project_monogram};

/// `--sidebar-row-content-inset`.
const ROW_INSET: f32 = 10.0;
/// `--sidebar-content-inset`.
const CONTENT_INSET: f32 = 8.0;

/// Upstream's tabular figures (`tabular-nums`) on a type-scale style.
pub(crate) fn tnum(style: TextStyle) -> TextStyle {
    TextStyle {
        features: "'tnum' 1",
        ..style
    }
}

/// `--secondary-label`: row metadata (#8f8f8f in the dark sidebar).
fn secondary(p: &Palette) -> Color {
    p.sidebar_secondary_label
}

/// The colour a status speaks in.
fn tone(p: &Palette, tone: Tone) -> Color {
    match tone {
        Tone::Info => p.info_fg,
        Tone::Muted => p.muted_fg,
        Tone::Warning => p.warning_fg,
        Tone::Indigo => p.indigo,
        Tone::Guest => p.guest_fg,
        Tone::Error => p.error_fg,
        Tone::Success => p.success_fg,
    }
}

fn status_icon(i: StatusIcon) -> &'static Icon {
    match i {
        StatusIcon::Connection => &icons::UNPLUG,
        StatusIcon::Working => &icons::CIRCLE_DASHED,
        StatusIcon::Waiting => &icons::CIRCLE_DOT_DASHED,
        StatusIcon::Input => &icons::MESSAGE_CIRCLE_QUESTION,
        StatusIcon::Request => &icons::USER_ROUND,
        StatusIcon::Approval => &icons::SHIELD_QUESTION,
        StatusIcon::Failed => &icons::CIRCLE_ALERT,
        StatusIcon::Done => &icons::CIRCLE_CHECK,
        StatusIcon::Woke => &icons::ALARM_CLOCK,
    }
}

/// `ProjectFavicon` / `ProjectMonogram` for a project without a favicon: its monogram on a tile of
/// the colour `deriveProjectIdentity` picks from the name (`size-4`, `rounded-[25%]`).
pub fn project_mark(p: &Palette, project: &Project) -> El {
    let color = p.project_colors[project_color_index(&project.name)];
    el().size(16.0, 16.0)
        .radius(4.0)
        .fill(color.tile)
        .center()
        .child(
            text(project_monogram(&project.name))
                .font(type_scale::MONOGRAM)
                .color(color.fg),
        )
}

/// `SidebarProviderStack` for a thread's provider: its logo at `size-3.5`, `opacity-60`. A
/// provider without a bundled logo shows nothing (upstream shows its initials when the
/// environment lists it).
fn provider_logo(p: &Palette, provider: &str) -> Option<El> {
    let (logo, color) = match provider {
        "codex" => (&icons::OPENAI, p.sidebar_fg),
        "claudeAgent" => (&icons::CLAUDE, p.provider_claude),
        _ => return None,
    };
    Some(icon(logo, 14.0).color(color).opacity(0.6))
}

/// The status in the time's place: icon, label and, while working, how long.
fn status_node(p: &Palette, status: &TopStatus, icon_size: f32) -> El {
    let color = tone(p, status.tone);
    let font = tnum(type_scale::XS_MEDIUM);
    let mut node = row()
        .gap(4.0)
        .center_y()
        .child(icon(status_icon(status.icon), icon_size).color(color))
        .child(text(status.label).font(font).color(color));
    if let Some(duration) = &status.duration {
        node = node.child(text(duration.clone()).font(font).color(color));
    }
    node
}

fn pin(p: &Palette) -> El {
    icon(&icons::PIN, 12.0)
        .color(p.muted_fg)
        .opacity(0.65)
        .label("Pinned")
}

/// The row surface every variant shares: rounded, the open thread filled, others filled on
/// hover, pressing opens it. It is also the hover group the row's controls light with, and the
/// source of upstream's context-menu (right-click, Menu key, Shift+F10) and rename (double
/// press, F2) gestures.
///
/// A card in Pinned or Active also gives its pointer gesture to the sidebar's reorder machine
/// (`on_drag`, upstream's `useSortable`). The floating preview is the same surface without
/// handlers, under its own key.
fn surface(
    p: &Palette,
    t: &Thread,
    active: bool,
    body: El,
    interactive: bool,
    draggable: Option<Section>,
    key: String,
) -> El {
    let id = t.id.clone();
    let hover_id = t.id.clone();
    let menu_id = t.id.clone();
    let rename_id = t.id.clone();
    let rename_title = t.title.clone();
    let key_id = t.id.clone();
    let key_title = t.title.clone();
    let drag_id = t.id.clone();
    let (fill, ring) = if active {
        (p.sidebar_row_active, p.sidebar_row_ring)
    } else {
        (Color::TRANSPARENT, Color::TRANSPARENT)
    };
    let mut out: El = body
        .key(key)
        .radius(6.0)
        .fill(fill)
        .border(1.0, ring)
        .hover_fill(if active { fill } else { p.sidebar_row_hover });
    if !interactive {
        return out;
    }
    out = out
        .role("button")
        .focusable(true)
        .hover_group()
        .on_press(move |s: &mut AppState| s.send(Intent::SelectThread(id.clone())))
        .on_hover_change(move |s: &mut AppState, inside, _| {
            actions::apply(
                s,
                Event::Hover {
                    thread: hover_id.clone(),
                    inside,
                },
            );
        })
        .on_secondary_press(move |s: &mut AppState, press, _| {
            let presets = actions::snooze_presets(s);
            actions::apply(
                s,
                Event::OpenMenu {
                    thread: menu_id.clone(),
                    at: [press.x, press.y],
                    presets,
                    from_search: false,
                },
            );
        })
        .on_double_press(move |s: &mut AppState| {
            actions::apply(
                s,
                Event::StartRename {
                    thread: rename_id.clone(),
                    title: rename_title.clone(),
                },
            );
        })
        .on_key(move |s: &mut AppState, event, _| {
            if event.key != Key::Function(2) || event.mods != Mods::default() {
                return false;
            }
            actions::apply(
                s,
                Event::StartRename {
                    thread: key_id.clone(),
                    title: key_title.clone(),
                },
            );
            true
        });
    if let Some(section) = draggable {
        out = out.on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            drag::pointer(s, tx, &drag_id, drag::kernel_section(section), d);
        });
    }
    if active {
        // `resolveSidebarRowAccessibility`'s `aria-current="page"`.
        out = out.current(Current::Page);
    }
    out
}

struct RowInfo<'a> {
    status: ThreadStatus,
    unread: bool,
    woke: bool,
    active: bool,
    recede: bool,
    top: Option<TopStatus>,
    project: Option<&'a Project>,
}

fn info<'a>(s: &'a AppState, t: &Thread) -> RowInfo<'a> {
    let now = s.model.now_ms;
    let status = row_status(t);
    let unread = has_unseen_completion(t);
    let woke = is_woke(t, now);
    let active = s.selected_thread() == Some(&t.id);
    RowInfo {
        status,
        unread,
        woke,
        active,
        recede: should_recede(status, unread, woke, active, false),
        top: top_status(t, now),
        project: s.model.project(&t.project),
    }
}

/// `sidebarCardHeightRem` for the default card (title on the middle line, nothing wraps).
fn card_height(middle: bool, bottom: bool) -> f32 {
    16.0 + 20.0 + if middle { 24.0 } else { 0.0 } + if bottom { 18.0 } else { 0.0 }
}

/// The three-line card (`variant="card"`), its lines as `layout` places items. `section` decides
/// whether the card starts a drag (Pinned and Active do; Working cards only open).
pub fn card(s: &AppState, t: &Thread, layout: &Layout, section: Section) -> El {
    card_impl(s, t, layout, section, false, None)
}

/// The carried card (`SortableThreadRow`'s lifted row): the same content, no handlers, its
/// status slot given to the drop-verb badge, under its own key so the drop's row keeps its
/// retained identity.
pub fn card_preview(
    s: &AppState,
    t: &Thread,
    layout: &Layout,
    verb: Option<SidebarDropVerb>,
) -> El {
    card_impl(s, t, layout, Section::Active, true, verb)
}

fn card_impl(
    s: &AppState,
    t: &Thread,
    layout: &Layout,
    section: Section,
    preview: bool,
    verb: Option<SidebarDropVerb>,
) -> El {
    let p = palette(s.dark);
    let r = info(s, t);
    let now = s.model.now_ms;
    let show_controls = !preview && actions::controls_visible(s, &t.id);
    let title_line = [Line::Top, Line::Middle, Line::Bottom]
        .into_iter()
        .find(|&l| layout.line(l).iter().any(|t| t.id == ItemId::Title))
        .unwrap_or(Line::Middle);
    let item = |tok: &Token| -> Option<El> {
        match tok.id {
            ItemId::ProjectIcon => r.project.map(|pr| project_mark(&p, pr)),
            ItemId::ProjectName => r.project.map(|pr| {
                text(pr.name.clone())
                    .font(type_scale::XS)
                    .color(secondary(&p))
                    .truncate()
            }),
            ItemId::Environment if !t.environment_label.is_empty() => {
                let mark = icon(icons::machine(&t.environment_machine), 14.0).color(p.muted_fg);
                Some(if tok.form == Some(crate::layout::Form::Compact) {
                    mark.label(t.environment_label.clone())
                } else {
                    row()
                        .gap(6.0)
                        .center_y()
                        .min_w(0.0)
                        .shrink()
                        .child(mark)
                        .child(
                            text(t.environment_label.clone())
                                .font(type_scale::XS)
                                .color(secondary(&p))
                                .truncate(),
                        )
                })
            }
            ItemId::Agents => provider_logo(&p, &t.provider),
            ItemId::Spacer => Some(el().grow(1.0).min_w(0.0)),
            ItemId::Time => Some(match &r.top {
                Some(top) => status_node(&p, top, 14.0),
                None => text(compact_time(now, t.updated_at_ms))
                    .font(tnum(type_scale::XS))
                    .color(secondary(&p)),
            }),
            ItemId::Title => Some(title(s, &p, t, &r, preview)),
            // Branch is hidden in the default layout; terminals, subagents, pull requests and
            // issues have no data in the model yet.
            _ => None,
        }
    };
    let has_content = |tok: &Token| match tok.id {
        ItemId::ProjectIcon | ItemId::ProjectName => r.project.is_some(),
        ItemId::Environment => !t.environment_label.is_empty(),
        ItemId::Branch => t.branch.is_some(),
        ItemId::Terminals | ItemId::Subagents | ItemId::PullRequest | ItemId::Issues => false,
        ItemId::Agents | ItemId::Spacer | ItemId::Time | ItemId::Title => true,
    };
    let lines = resolve_sidebar_row_lines(layout, title_line, &layout.keep_lines, has_content);
    // A time that ends the top line sits in the status slot at the card's corner.
    let slot_time = layout.top.last().filter(|t| t.id == ItemId::Time);
    let top_tokens: Vec<&Token> = lines
        .top
        .iter()
        .flatten()
        .filter(|t| Some(*t) != slot_time)
        .collect();
    let leading = usize::from(
        top_tokens
            .first()
            .is_some_and(|t| t.id == ItemId::ProjectIcon),
    );
    let pinned = t.pinned_at_ms.is_some();

    let mut left = row().grow(1.0).min_w(0.0).gap(6.0).center_y();
    for (i, tok) in top_tokens.iter().enumerate() {
        if i == leading && pinned {
            // The pin sits after a leading project icon.
            left = left.child(pin(&p));
        }
        if let Some(node) = item(tok) {
            left = left.child(node);
        }
    }
    if pinned && leading >= top_tokens.len() {
        left = left.child(pin(&p));
    }
    let mut top = row().w_full().h(20.0).gap(6.0).center_y().child(left);
    if slot_time.is_some() || preview {
        top = top.child(card_status_slot(
            s,
            &p,
            t,
            &r,
            now,
            show_controls,
            preview,
            verb,
        ));
    }

    let line = |tokens: &[Token]| -> El {
        let mut out = row().w_full().gap(6.0).center_y().min_w(0.0);
        for node in tokens.iter().filter_map(&item) {
            out = out.child(node);
        }
        out
    };
    let mut body = col()
        .w_full()
        .h(card_height(lines.middle.is_some(), lines.bottom.is_some()));
    body = body.px(ROW_INSET).py(CONTENT_INSET).child(top);
    if let Some(tokens) = &lines.middle {
        body = body.child(line(tokens).mt(4.0).h(20.0));
    }
    if let Some(tokens) = &lines.bottom {
        body = body.child(line(tokens).mt(2.0).min_h(16.0));
    }
    let label = accessibility_label(
        &t.title,
        r.top.as_ref().map(|s| s.label),
        r.project.map(|p| p.name.as_str()),
    );
    let key = if preview {
        format!("sidebar/drag-preview/{}", t.id.0)
    } else {
        format!("sidebar/thread/{}", t.id.0)
    };
    let draggable =
        (!preview && matches!(section, Section::Pinned | Section::Active)).then_some(section);
    let surface = surface(&p, t, r.active && !preview, body, !preview, draggable, key);
    let mut card = if preview {
        surface
    } else {
        surface.label(label)
    };
    if !preview && r.recede && matches!(r.status, ThreadStatus::Preparing | ThreadStatus::Running) {
        card = card.opacity(0.7);
    }
    if preview {
        return card;
    }
    col().w_full().py(drag::CARD_INSET).child(card)
}

/// The card's corner slot: the status (or activity time), which the pointer swaps for the row's
/// hover controls and a drag swaps for its drop-verb badge. Upstream `statusInSlot` in
/// `SidebarThreadRow`: a 32 pt minimum so the controls hang left from a stable right edge.
fn card_status_slot(
    s: &AppState,
    p: &Palette,
    t: &Thread,
    r: &RowInfo,
    now: i64,
    show_controls: bool,
    preview: bool,
    verb: Option<SidebarDropVerb>,
) -> El {
    if let Some(verb) = verb {
        return row()
            .min_w(32.0)
            .h(20.0)
            .justify_end()
            .center_y()
            .child(drag_view::drop_badge(p, verb));
    }
    if preview {
        // The lifted row's status and time give way to the (empty) destination slot.
        return row().min_w(32.0).h(20.0).justify_end().center_y();
    }
    let slot = match &r.top {
        Some(status) => status_node(p, status, 16.0),
        None => text(compact_time(now, t.updated_at_ms))
            .font(tnum(type_scale::XS))
            .color(secondary(p)),
    };
    // A Woke status is a button that stays put; every other status and time gives way.
    let hidden = show_controls && !r.woke;
    let time = slot.group_opacity(if hidden { 0.0 } else { 1.0 }, 0.0);
    let controls = row_controls::card_controls(s, p, t)
        .group_opacity(if show_controls { 1.0 } else { 0.0 }, 1.0)
        .pin(None, Some(0.0), Some(0.0), Some(0.0))
        .mr(-8.0);
    row()
        .min_w(32.0)
        .h(20.0)
        .justify_end()
        .center_y()
        .child(time)
        .child(controls)
}

/// The card's title, or its inline rename field while `State::Renaming` names this thread.
fn title(s: &AppState, p: &Palette, t: &Thread, r: &RowInfo, preview: bool) -> El {
    if !preview && actions::rename_active(s, &t.id) {
        return rename::input(s, p, t);
    }
    let font = if r.recede {
        type_scale::SM
    } else {
        type_scale::SM_MEDIUM
    };
    let mut title = text(t.title.clone())
        .font(font)
        .color(p.sidebar_fg)
        .truncate()
        .min_w(48.0);
    if r.recede {
        title = title.opacity(0.75);
    } else if r.status == ThreadStatus::Failed && !r.unread && !r.woke {
        title = title.opacity(0.95);
    }
    title
}

/// The one-line row of the Snoozed and Settled shelves (`variant="slim"`).
pub fn slim(s: &AppState, t: &Thread, section: Section) -> El {
    let p = palette(s.dark);
    let r = info(s, t);
    let now = s.model.now_ms;
    let settled_row = section == Section::Settled;
    let show_controls = actions::controls_visible(s, &t.id);
    let mut row_el = row().w_full().h(36.0).px(ROW_INSET).gap(10.0).center_y();
    if let Some(project) = r.project {
        // Faded (upstream also greys it) until hovered, unless it is the open thread.
        let faded = !r.active || settled_row;
        row_el = row_el.child(project_mark(&p, project).opacity(if faded { 0.4 } else { 1.0 }));
    }
    let (color, dim) = if settled_row && !r.active {
        (secondary(&p), 1.0)
    } else if r.recede {
        (secondary(&p), 1.0)
    } else if r.active
        || r.woke
        || matches!(r.status, ThreadStatus::NeedsInput | ThreadStatus::Request)
    {
        (p.sidebar_fg, 1.0)
    } else if r.unread {
        (p.muted_fg, 1.0)
    } else {
        (secondary(&p), 0.7)
    };
    let font = if r.recede {
        type_scale::SM
    } else {
        type_scale::SM_MEDIUM
    };
    if actions::rename_active(s, &t.id) {
        row_el = row_el.child(rename::input(s, &p, t));
    } else {
        row_el = row_el.child(
            text(t.title.clone())
                .font(font)
                .color(color)
                .opacity(dim)
                .truncate()
                .grow(1.0)
                .min_w(48.0),
        );
    }
    if t.pinned_at_ms.is_some() {
        row_el = row_el.child(pin(&p));
    }
    let info_color = tone(&p, Tone::Info);
    let trailing = match (section, t.snoozed_until_ms) {
        (Section::Snoozed, Some(until)) => row()
            .gap(4.0)
            .center_y()
            .child(icon(&icons::ALARM_CLOCK, 12.0).color(info_color))
            .child(
                text(snooze_wake_label(until, now))
                    .font(tnum(type_scale::XS))
                    .color(info_color),
            ),
        _ if r.woke => {
            let warn = tone(&p, Tone::Warning);
            row()
                .gap(4.0)
                .center_y()
                .child(icon(&icons::ALARM_CLOCK, 12.0).color(warn))
                .child(text("Woke").font(type_scale::XS_MEDIUM).color(warn))
        }
        _ => {
            let at = if settled_row {
                settled_at(t)
            } else {
                t.updated_at_ms
            };
            text(compact_time(now, at))
                .font(tnum(type_scale::XS))
                .color(secondary(&p))
        }
    };
    let controls = match section {
        Section::Snoozed => row_controls::snoozed_controls(&p, t),
        _ => row_controls::settled_controls(&p, t),
    }
    .group_opacity(if show_controls { 1.0 } else { 0.0 }, 1.0)
    .pin(None, Some(0.0), Some(0.0), Some(0.0))
    .mr(-4.0);
    let hidden = show_controls && !r.woke;
    let trailing = trailing.group_opacity(if hidden { 0.0 } else { 1.0 }, 0.0);
    row_el = row_el.child(
        row()
            .min_w(32.0)
            .h(24.0)
            .justify_end()
            .center_y()
            .child(trailing)
            .child(controls),
    );
    let label = accessibility_label(
        &t.title,
        r.top.as_ref().map(|s| s.label),
        r.project.map(|p| p.name.as_str()),
    );
    let mut out = surface(
        &p,
        t,
        r.active,
        row_el,
        true,
        None,
        format!("sidebar/thread/{}", t.id.0),
    )
    .label(label);
    if r.recede && matches!(r.status, ThreadStatus::Preparing | ThreadStatus::Running) {
        out = out.opacity(0.7);
    }
    out
}
