//! A pending approval in the timeline: what the agent asks to run, why, and the answers offered.
//!
//! Upstream: `apps/web/src/components/chat/TimelinePendingApprovalRow.tsx`,
//! `ComposerPendingApprovalActions.tsx` and `ApprovalText.tsx` at `UPSTREAM`, drawn through
//! `WorkLog.tsx`'s `WorkLogRow`. The row shows the request as a monospace block (characters a
//! screen would not draw are named), the app or reason under it, a warning that the run waits,
//! the provider's answers as inline buttons, and a "Why am I being asked this?" note for a
//! full-access override.
//!
//! The approval text scan is the kernel's [`t3_kernel::approval_text_parts`] (upstream
//! `approvalTextParts`); this file draws it. The cut and clipped notes depend on the laid-out
//! height of the box, which is read from Rune's layout (`memo::layout_size`) the frame after the
//! box first draws.
//!
//! Not here yet: `pushHooks` details (the kernel does not model them), the responding state
//! (`respondingRequestIds`; the model has no client-side request tracking yet), and
//! `canOperateThread` (every open thread is operable here). Upstream opens the override note on
//! hover in a popover; this draws Rune's help tooltip instead; the card's still-differs list
//! carries the rest.

use rune::machine::Effects;
use rune::{Align, Color, El, ScrollSpec, Side, Span, col, el, icon, rich, row, text};
use t3_kernel::{
    APPROVAL_TEXT_LIMIT, AppState, ApprovalDecision, ApprovalOption, FullAccessOverride, Intent,
    PendingApproval, approval_text_parts,
};
use t3_ui::palette::over;
use t3_ui::primitives::menu::{Menu, MenuItem, MenuWidth};
use t3_ui::{Palette, type_scale};

use crate::LANE_MAX;
use crate::icons;

/// `WorkLogLine`'s `min-h-6`.
const LINE_MIN_H: f32 = 24.0;
/// `ApprovalText`'s `text-xs leading-5`: 12 points on a 20 point line.
const CODE: rune::TextStyle = type_scale::XS.lh(20.0).mono();
/// `size-4` marks inside the 24 pt cell.
const ICON_SIZE: f32 = 16.0;
/// `WorkLogLine`'s icon cell (`w-6`) and the `gap-1.5` beside it.
const ICON_BOX: f32 = 24.0;
/// `gap-1.5`.
const ROW_GAP: f32 = 6.0;
/// `useRowClassName`'s `px-0.5`, standalone `py-0.5`.
const ROW_PAD_X: f32 = 2.0;
const ROW_PAD_Y: f32 = 2.0;
/// `rounded-md`.
const ROW_RADIUS: f32 = 6.0;
/// `WorkLogBlock` standalone `pb-2`.
const BLOCK_PB: f32 = 8.0;
/// The detail column's `ms-7.5`: its text starts under the row's label column.
const DETAIL_INSET: f32 = 30.0;
/// `flex flex-col gap-1 pb-1 text-xs`.
const DETAIL_GAP: f32 = 4.0;
const DETAIL_PB: f32 = 4.0;
/// `ApprovalText`'s `max-h-40`.
const BOX_MAX_H: f32 = 160.0;
/// The actions row's `gap-x-2`; Rune's `.gap` sets both axes, so the wrapped row-gap is 8 too
/// (upstream `gap-y-1`).
const ACTIONS_GAP: f32 = 8.0;
/// Inline buttons' `gap-0.5`.
const INLINE_GAP: f32 = 2.0;
/// `size-3` marks in the warning line, the inline buttons and the menu rows.
const SMALL_ICON: f32 = 12.0;
/// `disabled:opacity-64`.
const DISABLED_OPACITY: f32 = 0.64;
/// `rounded-xs` behind a named character run.
const SPAN_RADIUS: f32 = 2.0;

/// `--warning-surface` is `warning` at 8% (light) or 16% (dark) over the page; Chromium paints
/// the transparent mix on the row's surface, so flatten it there.
fn warning_surface(p: &Palette) -> Color {
    // TODO(t3-ui): --warning-surface (warning at 8% light / 16% dark, flattened).
    over(p.bg, p.warning, if p.dark { 0.16 } else { 0.08 })
}

// ---------------------------------------------------------------------------------------------
// State (`Menu`): upstream keeps one Base UI menu per approval row.

/// Which row's "More approval options" menu is open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// No menu is open.
    #[default]
    Closed,
    /// The menu of the approval with this request id is open.
    Open { request: String },
}

/// What the More trigger and the menu report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The trigger of the approval with this request id was pressed.
    Open(String),
    /// The menu was dismissed (Escape, an outside press, or a picked row).
    Close,
}

/// The menu's transitions: one menu at a time, and a close from either phase is the same.
pub fn step(state: &mut State, event: Event) -> Effects<()> {
    match (&*state, event) {
        (_, Event::Close) => *state = State::Closed,
        (_, Event::Open(request)) => *state = State::Open { request },
    }
    Effects::none()
}

/// UI state only this feature's approval rows add.
#[derive(Default)]
pub struct ApprovalState {
    pub menu: State,
}

fn menu_is_open(s: &AppState, request: &str) -> bool {
    matches!(
        s.slots.get::<ApprovalState>(),
        Some(ApprovalState { menu: State::Open { request: open } }) if open == request
    )
}

fn open_menu(s: &mut AppState, request: &str) {
    let menu = &mut s.slots.get_mut::<ApprovalState>().menu;
    step(menu, Event::Open(request.to_owned()));
}

fn close_menu(s: &mut AppState) {
    let menu = &mut s.slots.get_mut::<ApprovalState>().menu;
    step(menu, Event::Close);
}

/// The key of a row's More trigger (`Menu::new(key).trigger_el()` names it `{key}-trigger`).
fn more_key(request: &str) -> String {
    format!("approval/{request}/more-trigger")
}

// ---------------------------------------------------------------------------------------------
// The row

/// One approval as a timeline row inside the chat lane. The caller gives the lane's width so the
/// approval text measures at the width it draws.
pub(crate) fn approval_row(s: &AppState, approval: &PendingApproval, lane_w: f32) -> El {
    let p = t3_ui::palette(s.dark);
    let lane = lane_w.min(LANE_MAX);
    let label_w = (lane - ROW_PAD_X * 2.0 - ICON_BOX - ROW_GAP).max(0.0);
    let request = approval.request.0.clone();
    let mut details = col()
        .key(format!("approval/{request}/details"))
        .ml(DETAIL_INSET)
        .min_w(0.0)
        .gap(DETAIL_GAP)
        .pb(DETAIL_PB);
    if let Some(app) = approval.app_name.as_deref().filter(|a| !a.is_empty()) {
        details = details.child(
            text(app.to_owned())
                .font(type_scale::XS)
                .color(p.muted_fg)
                .wrap_anywhere()
                .selectable(true),
        );
    }
    if let Some(reason) = approval.reason.as_deref().filter(|r| !r.is_empty()) {
        details = details.child(
            text(reason.to_owned())
                .font(type_scale::XS)
                .color(p.muted_fg)
                .wrap_anywhere()
                .selectable(true),
        );
    }
    details = details.child(status_row(s, &p, approval));

    let line = row()
        .key(format!("approval/{request}/line"))
        .w_full()
        .min_h(LINE_MIN_H)
        .gap(ROW_GAP)
        .items_start()
        .child(
            el().w(ICON_BOX)
                .h(ICON_BOX)
                .center()
                .child(icon(icons::work_icon(approval.kind.icon()), ICON_SIZE).color(p.muted_fg)),
        )
        .child(
            col()
                .key(format!("approval/{request}/label"))
                .min_w(0.0)
                .grow(1.0)
                .max_w(label_w)
                .child(approval_text(
                    &p,
                    &request,
                    approval.text(),
                    approval.kind.detail_label(),
                )),
        );

    // `WorkLogRow role="group" aria-label={kind label}` with `px-0.5 py-0.5`, then the
    // standalone `WorkLogBlock`'s `pb-2`.
    col().w_full().items_center().child(
        col().w_full().max_w(LANE_MAX).pb(BLOCK_PB).child(
            col()
                .key(format!("approval/{request}/row"))
                .w_full()
                .px(ROW_PAD_X)
                .py(ROW_PAD_Y)
                .radius(ROW_RADIUS)
                .role("group")
                .label(approval.kind.label())
                .child(line)
                .child(details),
        ),
    )
}

/// `ApprovalText`: the text as it will run, with the middle cut out when it is too long, and a
/// note when a box scrolls.
fn approval_text(p: &Palette, request: &str, value: &str, label: &str) -> El {
    let scan = approval_text_parts(value, APPROVAL_TEXT_LIMIT);
    let cut = scan.hidden_length > 0;
    let head_key = format!("approval/{request}/text");
    let mut body = col()
        .key(format!("approval/{request}/approval-text"))
        .w_full()
        .min_w(0.0)
        .child(approval_box(p, &head_key, &scan.parts, Some(label), false));
    let mut clipped = box_clipped(&head_key);
    if cut {
        body = body
            .child(note(
                p,
                format!("{} The text ends with:", hidden_note(scan.hidden_length)),
            ))
            .child(approval_box(
                p,
                &format!("{head_key}/tail"),
                &scan.tail,
                None,
                true,
            ));
        clipped |= box_clipped(&format!("{head_key}/tail"));
        if clipped {
            body = body.child(note(p, "Scroll each part to read all of it.".to_owned()));
        }
    } else if clipped {
        body = body.child(note(p, "Scroll to read all of it.".to_owned()));
    }
    body
}

/// One `code` box: the parts, with named character runs on the warning surface, inside a
/// `max-h-40` scroll viewport. `from_end` opens it at its last line.
fn approval_box(
    p: &Palette,
    key: &str,
    parts: &[t3_kernel::ApprovalTextPart],
    label: Option<&str>,
    from_end: bool,
) -> El {
    let mut content = String::new();
    let mut spans = Vec::new();
    for part in parts {
        let start = content.len();
        content.push_str(&part.text);
        if part.named {
            spans.push(
                Span::new(start, content.len())
                    .bg(warning_surface(p), 0.0)
                    .color(p.warning_fg),
            );
        }
    }
    let spec = if from_end {
        ScrollSpec::stick_bottom()
    } else {
        ScrollSpec::default()
    };
    let mut box_el = col()
        .key(format!("{key}/box"))
        .w_full()
        .min_w(0.0)
        .max_h(BOX_MAX_H)
        .scroll(spec)
        .role("code")
        // `tabIndex={0}` and `focus-visible:ring-2 ring-inset ring-ring/70`: the box scrolls
        // with the keyboard too.
        .focusable(true)
        .focus_ring(2.0, -2.0, p.ring);
    if let Some(label) = label {
        // The row's code box is named for what it holds ("Command", "File to read").
        box_el = box_el.label(label.to_owned());
    }
    box_el.child(
        rich(content, spans)
            .key(format!("{key}/text"))
            .w_full()
            .font(CODE)
            .color(p.fg)
            .wrap_anywhere()
            .selectable(true)
            .span_radius(SPAN_RADIUS),
    )
}

/// Whether a code box's text runs past its `max-h-40`: its natural height, read from layout.
fn box_clipped(key: &str) -> bool {
    rune::memo::layout_size(&format!("{key}/text"))
        .is_some_and(|[_, height]| height > BOX_MAX_H + 1.0)
}

/// `text-warning-foreground text-xs`: the cut note and the scroll notes.
fn note(p: &Palette, value: String) -> El {
    text(value)
        .font(type_scale::XS)
        .color(p.warning_fg)
        .wrap_anywhere()
        .selectable(true)
}

/// Upstream's `… N characters in the middle are not shown.` sentence (singular for one).
fn hidden_note(hidden: usize) -> String {
    let count = grouped(hidden);
    if hidden == 1 {
        format!("… {count} character in the middle is not shown.")
    } else {
        format!("… {count} characters in the middle are not shown.")
    }
}

/// `toLocaleString()` at the default (`en-US`) locale: commas between thousands.
fn grouped(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Status and answers (`ComposerPendingApprovalActions`)

/// The wrapping line under the detail: "Waiting for approval", the answers, and the override
/// link, or the provider-gone warning.
fn status_row(s: &AppState, p: &Palette, approval: &PendingApproval) -> El {
    let mut actions = row()
        .key(format!("approval/{}/status", approval.request.0))
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .items_center()
        .gap(ACTIONS_GAP);
    if approval.can_respond {
        actions = actions
            .child(
                row()
                    .gap(4.0)
                    .items_center()
                    .child(icon(&icons::SHIELD, SMALL_ICON).color(p.warning))
                    .child(
                        text("Waiting for approval")
                            .font(type_scale::XS)
                            .color(p.warning),
                    ),
            )
            .child(
                text("·")
                    .font(type_scale::XS)
                    .color(p.muted_fg)
                    .a11y_hidden(),
            )
            .child(primary_actions(s, p, approval));
    } else {
        actions = actions.child(
            text("Provider process is gone. Interrupt or restart the run to respond.")
                .font(type_scale::XS)
                .color(p.warning)
                .wrap_anywhere()
                .selectable(true),
        );
    }
    if let Some(override_) = approval.full_access_override {
        // Upstream: a Popover whose trigger is a muted InlineButton. Rune has no popover
        // primitive; its help tooltip is the same tooltip-styled card, opened on hover.
        actions = actions.child(
            text(FullAccessOverride::QUESTION)
                .key(format!("approval/{}/override", approval.request.0))
                .font(type_scale::XS_MEDIUM)
                .color(p.muted_fg)
                .help(override_.explanation())
                .help_above()
                .help_delay(0.1),
        );
    }
    actions
}

/// The Decline/Approve buttons and the More menu trigger, in the provider's option order.
fn primary_actions(s: &AppState, p: &Palette, approval: &PendingApproval) -> El {
    let mut actions = row()
        .key(format!("approval/{}/actions", approval.request.0))
        .gap(ACTIONS_GAP)
        .items_center()
        .flex_wrap();
    for option in approval.primary_options() {
        actions = actions.child(inline_option(p, approval, option));
    }
    if approval.more_options().next().is_some() {
        actions = actions.child(more_trigger(s, p, approval));
    }
    actions
}

/// One inline answer button (`InlineButton`): tone `default` for Accept, `muted` otherwise, a
/// warning icon beside a warned option, and a help tooltip carrying the warning.
fn inline_option(p: &Palette, approval: &PendingApproval, option: &ApprovalOption) -> El {
    // The caller draws these only while the provider can answer; keep the guard so a future
    // not-operable thread disables them like upstream's `canOperateThread`.
    let disabled = !approval.can_respond;
    let ink = if option.decision == ApprovalDecision::Accept {
        p.fg
    } else {
        p.muted_fg
    };
    let mut content = row().gap(INLINE_GAP).items_center();
    if option.warning.is_some() {
        // The icon takes the button's own ink; the menu's warning rows tint theirs instead.
        content = content.child(icon(&icons::TRIANGLE_ALERT, SMALL_ICON).color(ink));
    }
    content = content.child(
        text(option.label.clone())
            .font(type_scale::XS_MEDIUM)
            .color(ink)
            .wrap_anywhere(),
    );
    let request = approval.request.clone();
    let decision = option.decision;
    let mut button = row()
        .key(format!(
            "approval/{}/answer/{}",
            approval.request.0,
            decision_key(decision)
        ))
        .role("button")
        .label(option.label.clone())
        .focusable(!disabled)
        .focus_ring(2.0, 0.0, p.ring)
        .child(content);
    if let Some(warning) = &option.warning {
        button = button
            .description(warning.clone())
            .help(warning.clone())
            .help_above();
    }
    if disabled {
        return button.opacity(DISABLED_OPACITY).disabled(true);
    }
    button.on_press(move |s: &mut AppState| {
        if let Some(thread) = s.selected_thread().cloned() {
            s.send(Intent::RespondToApproval {
                thread,
                request: request.clone(),
                decision,
            });
        }
    })
}

/// The More trigger: the inline "More" button, with the menu's anchor and ARIA on it.
fn more_trigger(s: &AppState, p: &Palette, approval: &PendingApproval) -> El {
    let request = approval.request.0.clone();
    let open = menu_is_open(s, &request);
    let press_key = request.clone();
    let trigger = row()
        .key(more_key(&request))
        .role("button")
        .label("More approval options")
        .focusable(true)
        .focus_ring(2.0, 0.0, p.ring)
        .child(text("More").font(type_scale::XS_MEDIUM).color(p.muted_fg))
        .on_press(move |s: &mut AppState| open_menu(s, &press_key));
    menu(approval, open).trigger(trigger).trigger_el()
}

/// The open menu's popup, anchored to the More trigger. The caller attaches it at the feature
/// root so the timeline's scroll viewport does not clip it.
pub(crate) fn popup(s: &AppState, p: &Palette) -> Option<El> {
    let Some(ApprovalState {
        menu: State::Open { request },
    }) = s.slots.get::<ApprovalState>()
    else {
        return None;
    };
    let approval = s
        .model
        .approvals
        .iter()
        .find(|approval| &approval.request.0 == request)?;
    menu(approval, true).anchor(more_key(request)).popup(p)
}

/// One approval's More menu: every non-primary option, in the provider's order.
fn menu(approval: &PendingApproval, open: bool) -> Menu<AppState> {
    let mut menu = Menu::new(format!("approval/{}/more", approval.request.0))
        .open(open)
        .side(Side::Top)
        .align(Align::End)
        .width(MenuWidth::Content)
        .on_close(close_menu);
    for option in approval.more_options() {
        let request = approval.request.clone();
        let decision = option.decision;
        let disabled = !approval.can_respond;
        let mut item = MenuItem::new(option.label.clone())
            .key(format!(
                "approval/{}/more/{}",
                approval.request.0,
                decision_key(decision)
            ))
            .disabled(disabled)
            .close_on_select(true)
            .on_select(move |s: &mut AppState| {
                if let Some(thread) = s.selected_thread().cloned() {
                    s.send(Intent::RespondToApproval {
                        thread,
                        request: request.clone(),
                        decision,
                    });
                }
            });
        if option.warning.is_some() {
            // TODO(t3-ui): MenuItem's icon has no warning tone; upstream draws it text-warning.
            item = item.icon(&icons::TRIANGLE_ALERT);
        }
        menu = menu.item(item);
    }
    menu
}

fn decision_key(decision: ApprovalDecision) -> &'static str {
    match decision {
        ApprovalDecision::Accept => "accept",
        ApprovalDecision::AcceptForSession => "accept-for-session",
        ApprovalDecision::AcceptAlways => "accept-always",
        ApprovalDecision::Decline => "decline",
        ApprovalDecision::Cancel => "cancel",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_thousands_like_the_default_locale() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(4_000), "4,000");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }

    /// `gt`'s plural on `hiddenLength`: one character, then characters.
    #[test]
    fn hidden_note_pluralises() {
        assert_eq!(hidden_note(1), "… 1 character in the middle is not shown.");
        assert_eq!(
            hidden_note(4_000),
            "… 4,000 characters in the middle are not shown."
        );
    }

    #[test]
    fn one_menu_is_open_at_a_time() {
        let mut state = State::Closed;
        step(&mut state, Event::Open("a".into()));
        assert_eq!(
            state,
            State::Open {
                request: "a".into()
            }
        );
        step(&mut state, Event::Open("b".into()));
        assert_eq!(
            state,
            State::Open {
                request: "b".into()
            }
        );
        step(&mut state, Event::Close);
        assert_eq!(state, State::Closed);
        // Closing a closed menu stays closed.
        step(&mut state, Event::Close);
        assert_eq!(state, State::Closed);
    }
}
