//! The prompt box under the timeline. Upstream (at `UPSTREAM`):
//! `apps/web/src/components/chat/ChatComposer.tsx` (the form and its body/footer, default state),
//! `apps/web/src/components/chat/ComposerSurface.tsx` (the glass card and its outline),
//! `apps/web/src/components/chat/ComposerFooterControls.tsx` and
//! `apps/web/src/components/chat/ComposerControlsBar.tsx` (the footer row the send action ends),
//! `apps/web/src/components/chat/ComposerPrimaryActions.tsx` (the Send/Stop button) and
//! `apps/web/src/composerPlaceholder.ts` (the placeholder).
//!
//! A thread is open and nothing else fills the composer: no attachments, banners, slash or mention
//! menus, pending approval or user input. The model picker, effort, permissions, attach button and
//! speech controls are other cards; where they sit (the footer's grown left side) the row keeps
//! the space empty.

mod actions;
mod card;
mod send;

use std::collections::HashMap;

use rune::{Cx, TextEdit, row};
use t3_kernel::{AppState, Feature, Intent, Region, ThreadId, ThreadStatus, View};
use t3_ui::{Palette, palette};

pub const FEATURES: &[Feature] = &[Feature {
    id: "composer",
    region: Region::Composer,
    order: 0,
    view,
}];

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    // An idle thread with an empty draft: the send button is disabled.
    ("composer-default", |s| open(s, "t-3")),
    ("composer-empty-draft", |s| open(s, "t-3")),
    // A wrapped multi-line draft: the field grows line by line (and would scroll at its max).
    ("composer-long-draft", long_draft),
    // The running thread: Stop takes Send's place while the draft is empty.
    ("composer-running", |s| open(s, "t-1")),
    // Typing while the run continues turns the action into upstream's steer arrow.
    ("composer-running-draft", running_draft),
    ("composer-light", |s| {
        open(s, "t-3");
        s.dark = false;
    }),
];

/// UI state only this feature uses: one draft per thread, as upstream keeps a
/// `ComposerThreadDraftState` per draft target. Edits are content the user typed, not server data.
#[derive(Default)]
pub struct ComposerState {
    pub drafts: HashMap<ThreadId, TextEdit>,
}

fn view(s: &AppState, _cx: &mut Cx<AppState>) -> Option<View> {
    let id = s.selected_thread()?;
    let thread = s.model.thread(id)?;
    let p = palette(s.dark);
    // `None` until the field is first edited; an empty draft renders the same, so views never
    // need to seed the slot.
    let fallback = TextEdit::default();
    let edit = s
        .slots
        .get::<ComposerState>()
        .and_then(|state| state.drafts.get(id))
        .unwrap_or(&fallback);
    let has_content = send::has_sendable_content(&edit.text);
    // Upstream stops a run that is starting or preparing too (`deriveCanInterruptRunningThread`).
    let running = matches!(
        thread.status,
        ThreadStatus::Running | ThreadStatus::Preparing
    );
    Some(
        // `.chat-composer-lane`: 3 rem inline padding on a desktop window (48 pt), then the
        // composer stack's `max-w-(--chat-content-max-width)` centred. ChatView's overlay adds
        // `pt-1.5 sm:pt-2` above the stack and the `h-[calc(env(safe-area-inset-bottom)+1.25rem)]`
        // spacer (20 pt) below it.
        row()
            .key("composer/lane")
            .w_full()
            .px(48.0)
            .pt(8.0)
            .pb(20.0)
            .justify_center()
            .child(card::view(thread, edit, has_content, running, s.dark, &p)),
    )
}

/// Push the draft's trimmed text as a send and clear the field, upstream `sendComposer`'s happy
/// path. An empty (or whitespace-only) draft sends nothing.
pub(crate) fn submit(s: &mut AppState, thread: &ThreadId) {
    let draft = s
        .slots
        .get::<ComposerState>()
        .and_then(|state| state.drafts.get(thread))
        .map(|edit| edit.text.as_str())
        .unwrap_or_default();
    let text = send::trimmed_prompt(draft);
    if text.is_empty() {
        return;
    }
    s.send(Intent::SendMessage {
        thread: thread.clone(),
        text: text.to_owned(),
    });
    s.slots
        .get_mut::<ComposerState>()
        .drafts
        .entry(thread.clone())
        .or_default()
        .clear();
}

/// The card's fill is upstream's composer glass: `--card` at `--glass-opacity` (80%) over the
/// page. The composer region sits below the timeline rather than over it, so there is no blurred
/// timeline underneath to see through.
pub(crate) fn surface(p: &Palette) -> rune::Color {
    t3_ui::palette::over(p.bg, p.card, 0.8)
}

fn open(s: &mut AppState, id: &str) {
    s.route = t3_kernel::Route::Thread(ThreadId(id.into()));
}

fn set_draft(s: &mut AppState, id: &str, text: &str) {
    s.slots
        .get_mut::<ComposerState>()
        .drafts
        .insert(ThreadId(id.into()), TextEdit::new(text));
}

fn long_draft(s: &mut AppState) {
    open(s, "t-3");
    set_draft(
        s,
        "t-3",
        "Move the composer's placeholder into its own module.\n\
         Then give the field a two-line minimum like upstream's.\n\
         Check that a wrapped draft grows the card line by line,\n\
         and that the footer keeps the send button on the right.",
    );
}

fn running_draft(s: &mut AppState) {
    open(s, "t-1");
    set_draft(
        s,
        "t-1",
        "Actually, wait for the tests before you ship this.",
    );
}
