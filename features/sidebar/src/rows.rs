//! One thread in the sidebar: the three-line card (Pinned, Active and Working) and the slim
//! one-line row (Snoozed and Settled). Upstream `apps/web/src/components/sidebar/SidebarThreadRow.tsx`
//! (`variant` "card" and "slim"), `ProjectFavicon.tsx` / `ProjectMonogram.tsx` for the project
//! mark and `chat/ProviderInstanceIcon.tsx` for the provider logo.

use rune::{Color, El, Icon, TextStyle, col, el, icon, row, text};
use t3_kernel::{AppState, Intent, Project, Thread, ThreadStatus};
use t3_ui::{Palette, palette, type_scale};

use crate::icons;
use crate::layout::{ItemId, Layout, Line, Token, resolve_sidebar_row_lines};
use crate::sections::{Section, settled_at};
use crate::status::{
    StatusIcon, Tone, TopStatus, accessibility_label, compact_time, has_unseen_completion, is_woke,
    project_monogram, row_status, should_recede, snooze_wake_label, top_status,
};

/// `--sidebar-row-content-inset`.
const ROW_INSET: f32 = 10.0;
/// `--sidebar-content-inset`.
const CONTENT_INSET: f32 = 8.0;

/// Upstream's tabular figures (`tabular-nums`) on a type-scale style.
fn tnum(style: TextStyle) -> TextStyle {
    TextStyle {
        features: "'tnum' 1",
        ..style
    }
}

/// `--secondary-label`: row metadata.
fn secondary(p: &Palette) -> Color {
    // TODO(t3-ui): --secondary-label (#8f8f8f in the dark sidebar; muted-foreground in light).
    p.muted_fg
}

/// The colour a status speaks in.
fn tone(p: &Palette, tone: Tone) -> Color {
    match tone {
        // TODO(t3-ui): --info-foreground (blue-400 dark / blue-700 light).
        Tone::Info => p.primary,
        Tone::Muted => p.muted_fg,
        // TODO(t3-ui): --warning-foreground (amber-400 / amber-700).
        Tone::Warning => p.destructive,
        // TODO(t3-ui): text-indigo-300 dark / text-indigo-600 light.
        Tone::Indigo => p.primary,
        // TODO(t3-ui): --guest-foreground.
        Tone::Guest => p.muted_fg,
        // TODO(t3-ui): --error-foreground (red-400 / red-700).
        Tone::Error => p.destructive,
        // TODO(t3-ui): --success-foreground (emerald-400 / emerald-700).
        Tone::Success => p.sidebar_fg,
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

/// `ProjectFavicon` for a project without a favicon: its monogram on a tinted tile (`size-4`,
/// `rounded-[25%]`).
pub fn project_mark(p: &Palette, project: &Project) -> El {
    // TODO(t3-ui): the project icon colours (`projectIconColors.ts`: text-{colour}-400 dark /
    // -600 light, tile at 14% of it, picked by a hash of the name); muted text on accent here.
    // TODO(t3-ui): the monogram is 8.25px bold mono squeezed to the tile; XS_MEDIUM mono here.
    el().size(16.0, 16.0)
        .radius(4.0)
        .fill(p.accent)
        .center()
        .child(
            text(project_monogram(&project.name))
                .font(TextStyle {
                    family: rune::Family::Mono,
                    ..type_scale::XS_MEDIUM
                })
                .color(p.muted_fg),
        )
}

/// `SidebarProviderStack` for a thread's provider: its logo at `size-3.5`, `opacity-60`. A
/// provider without a bundled logo shows nothing (upstream shows its initials when the
/// environment lists it).
fn provider_logo(p: &Palette, provider: &str) -> Option<El> {
    let (logo, color) = match provider {
        "codex" => (&icons::OPENAI, p.sidebar_fg),
        // TODO(t3-ui): Claude's brand colour #d97757.
        "claudeAgent" => (&icons::CLAUDE, p.destructive),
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
/// hover, pressing opens it.
fn surface(p: &Palette, t: &Thread, active: bool, body: El) -> El {
    let id = t.id.clone();
    let (fill, ring) = if active {
        (p.sidebar_row_active, p.sidebar_row_ring)
    } else {
        (Color::TRANSPARENT, Color::TRANSPARENT)
    };
    body.key(format!("sidebar/thread/{}", t.id.0))
        .role("button")
        .focusable(true)
        .radius(6.0)
        .fill(fill)
        .border(1.0, ring)
        .hover_fill(if active { fill } else { p.sidebar_row_hover })
        .on_press(move |s: &mut AppState| s.send(Intent::SelectThread(id.clone())))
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

/// The three-line card (`variant="card"`), its lines as `layout` places items.
pub fn card(s: &AppState, t: &Thread, layout: &Layout) -> El {
    let p = palette(s.dark);
    let r = info(s, t);
    let now = s.model.now_ms;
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
            ItemId::Title => Some(title(&p, t, &r)),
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
    if slot_time.is_some() {
        let slot = match &r.top {
            Some(status) => status_node(&p, status, 16.0),
            None => text(compact_time(now, t.updated_at_ms))
                .font(tnum(type_scale::XS))
                .color(secondary(&p)),
        };
        top = top.child(
            row()
                .min_w(32.0)
                .h(20.0)
                .justify_end()
                .center_y()
                .child(slot),
        );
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
    let mut card = surface(&p, t, r.active, body).label(label);
    if r.recede && matches!(r.status, ThreadStatus::Preparing | ThreadStatus::Running) {
        card = card.opacity(0.7);
    }
    col().w_full().py(2.0).child(card)
}

/// The card's title: medium unless the row recedes, which also dims it to 75%.
fn title(p: &Palette, t: &Thread, r: &RowInfo) -> El {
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
    row_el = row_el.child(
        text(t.title.clone())
            .font(font)
            .color(color)
            .opacity(dim)
            .truncate()
            .grow(1.0)
            .min_w(48.0),
    );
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
    row_el = row_el.child(
        row()
            .min_w(32.0)
            .h(24.0)
            .justify_end()
            .center_y()
            .child(trailing),
    );
    let label = accessibility_label(
        &t.title,
        r.top.as_ref().map(|s| s.label),
        r.project.map(|p| p.name.as_str()),
    );
    let mut out = surface(&p, t, r.active, row_el).label(label);
    if r.recede && matches!(r.status, ThreadStatus::Preparing | ThreadStatus::Running) {
        out = out.opacity(0.7);
    }
    out
}
