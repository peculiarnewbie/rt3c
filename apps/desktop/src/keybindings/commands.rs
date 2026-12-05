//! What each bound command does in rt3c, following the upstream handler named on each arm (at
//! `UPSTREAM`). `run` returns whether the key was taken; upstream's handlers that return
//! `false` (or whose scope isn't mounted) let the key through, and so does every command rt3c
//! can't run yet.
//!
//! Upstream mounts handlers in scopes: the app shell and the command palette everywhere, the
//! chat route's commands on `/` and threads while the palette is closed, and the chat view's
//! commands only with a thread open (and also not while the palette is open).

use t3_kernel::{AppState, Intent, Route, ThemeMode};

pub fn run(s: &mut AppState, command: &str, repeat: bool) -> bool {
    match command {
        // `AppSidebarLayout.tsx`: toggles on every press, held keys included.
        "sidebar.toggle" => {
            s.send(Intent::ToggleSidebar);
            true
        }
        // `commandPaletteCommands.ts` `toggleOverlay`: taken, but a held key doesn't repeat it.
        "commandPalette.toggle" => {
            if !repeat {
                if t3_feature_command_palette::is_open(s) {
                    t3_feature_command_palette::close(s);
                } else {
                    t3_feature_command_palette::open(s);
                }
            }
            true
        }
        // `commandPaletteCommands.ts`: System → Light → Dark → System.
        // Upstream also toasts "Appearance: <mode>"; rt3c has no toasts yet.
        "appearance.cycle" => {
            if !repeat {
                s.send(Intent::SetTheme(next_appearance(s.theme)));
            }
            true
        }
        "chat.new" if chat_route(s) => {
            chat_new(s);
            true
        }
        "chat.newLocal" if chat_route(s) => {
            start_new_local(s);
            true
        }
        "rightPanel.toggle"
        | "rightPanel.close"
        | "diff.toggle"
        | "modelPicker.toggle"
        | "thread.pin"
        | "thread.settle"
        | "thread.copyReference"
            if chat_view(s) =>
        {
            chat_view_command(s, command, repeat)
        }
        _ => false,
    }
}

/// `APPEARANCE_OPTIONS` order in `CommandPaletteThemeItems.tsx`.
fn next_appearance(mode: ThemeMode) -> ThemeMode {
    match mode {
        ThemeMode::System => ThemeMode::Light,
        ThemeMode::Light => ThemeMode::Dark,
        ThemeMode::Dark => ThemeMode::System,
    }
}

/// `chatRouteCommands.ts`'s scope: the chat route (home or a thread), not Settings, and not
/// while the command palette is open.
fn chat_route(s: &AppState) -> bool {
    matches!(s.route, Route::Home | Route::Thread(_)) && !t3_feature_command_palette::is_open(s)
}

/// `useChatShortcuts`: a thread is open in the chat view and the palette is closed.
fn chat_view(s: &AppState) -> bool {
    s.selected_thread().is_some_and(|id| s.model.thread(id).is_some())
        && !t3_feature_command_palette::is_open(s)
}

/// The open thread, as the chat view's commands act on it.
fn open_thread(s: &AppState) -> Option<&t3_kernel::Thread> {
    s.selected_thread().and_then(|id| s.model.thread(id))
}

/// `chat.new` in `chatRouteCommands.ts`: with exactly one project (or none) start a thread in
/// the current context; otherwise ask where with the "New thread in…" picker
/// (`shouldCreateNewThreadInCurrentProject(false, open, total)`). rt3c has no archived
/// projects, so every project counts as open.
fn chat_new(s: &mut AppState) {
    let projects = s.model.projects.len();
    if projects == 1 || projects == 0 {
        start_new_local(s);
    } else {
        t3_feature_command_palette::open_new_thread_in(s);
    }
}

/// `startNewLocal` → `startNewThreadFromContext` (`lib/chatThreadActions.ts`): the open
/// thread's project, else the default project; with neither, the "New thread in…" picker.
/// Upstream's default project is the last-used one, then the first in sidebar order; rt3c
/// doesn't track last use yet, so it takes the first project.
fn start_new_local(s: &mut AppState) {
    let project = s
        .selected_thread()
        .and_then(|id| s.model.thread(id))
        .map(|thread| thread.project.clone())
        .or_else(|| s.model.projects.first().map(|project| project.id.clone()));
    match project {
        Some(project) => s.send(Intent::NewThread { project }),
        None => t3_feature_command_palette::open_new_thread_in(s),
    }
}

/// The chat view's commands (`ChatView.tsx`, `useRightPanelActions.ts`,
/// `composerShortcuts.ts`). rt3c's right panel holds only the diff, so the diff is its one
/// surface.
fn chat_view_command(s: &mut AppState, command: &str, repeat: bool) -> bool {
    // `useChatShortcuts`: an open popup (here the model picker) keeps the panel keys.
    let layer_open = t3_feature_composer::model_picker_open(s);
    match command {
        // `toggleRightPanel`: close when open, else open the thread's panel.
        "rightPanel.toggle" => {
            if layer_open {
                return false;
            }
            s.send(Intent::ToggleRightPanel);
            true
        }
        // `ChatView.tsx`: close the active surface; with none open, leave the key alone.
        "rightPanel.close" => {
            if layer_open || !s.right_panel_open {
                return false;
            }
            if !repeat {
                s.send(Intent::CloseDiff);
            }
            true
        }
        // `onToggleDiff`: `rightPanelStore.toggle(thread, "diff")`, keeping the diff's turn and
        // file.
        "diff.toggle" => {
            if s.right_panel_open {
                s.send(Intent::CloseDiff);
            } else {
                s.send(Intent::OpenDiff {
                    turn: s.diff.turn.clone(),
                    file: s.diff.file.clone(),
                });
            }
            true
        }
        // `useThreadLifecycle.tsx`: pin or unpin the open thread, first press only. An open
        // popup lets the key through. Upstream asks before unpinning only when
        // `confirmThreadUnpin` is on (off by default).
        "thread.pin" => {
            if layer_open {
                return false;
            }
            if !repeat && let Some(thread) = open_thread(s) {
                s.send(if thread.pinned_at_ms.is_some() {
                    Intent::UnpinThread(thread.id.clone())
                } else {
                    Intent::PinThread {
                        thread: thread.id.clone(),
                        order_key: None,
                    }
                });
            }
            true
        }
        // `useThreadLifecycle.tsx`: settle the open thread, or un-settle a settled one. Upstream
        // then moves on to the next sidebar thread (`settleAndAdvance`); rt3c stays on it.
        "thread.settle" => {
            if layer_open {
                return false;
            }
            if !repeat && let Some(thread) = open_thread(s) {
                s.send(if thread.settled {
                    Intent::UnsettleThread(thread.id.clone())
                } else {
                    Intent::SettleThread(thread.id.clone())
                });
            }
            true
        }
        // `ChatView.tsx`: copy the open thread's link (upstream copies its pull request's link
        // instead when it has one; rt3c has no pull requests yet).
        "thread.copyReference" => {
            if !repeat && let Some(thread) = open_thread(s) {
                s.send(Intent::CopyThreadReference(thread.id.clone()));
            }
            true
        }
        // `composerShortcuts.ts`: toggle the composer's model picker; a held key doesn't.
        "modelPicker.toggle" => {
            if !repeat {
                t3_feature_composer::toggle_model_picker(s);
            }
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use t3_kernel::{ProjectId, ThreadId, fixture};

    fn on_thread() -> AppState {
        AppState {
            model: fixture::sample_model(),
            route: Route::Thread(ThreadId("t-1".into())),
            ..AppState::default()
        }
    }

    #[test]
    fn chat_new_asks_where_with_several_projects() {
        let mut s = on_thread();
        assert!(run(&mut s, "chat.new", false));
        assert!(s.intents.is_empty());
        assert!(t3_feature_command_palette::is_open(&s));
    }

    #[test]
    fn chat_new_starts_in_the_only_project() {
        let mut s = on_thread();
        s.model.projects.truncate(1);
        assert!(run(&mut s, "chat.new", false));
        assert_eq!(
            s.intents,
            [Intent::NewThread {
                project: ProjectId("p-web".into())
            }]
        );
    }

    #[test]
    fn chat_new_local_starts_in_the_open_threads_project() {
        let mut s = on_thread();
        assert!(run(&mut s, "chat.newLocal", false));
        assert_eq!(
            s.intents,
            [Intent::NewThread {
                project: ProjectId("p-web".into())
            }]
        );
    }

    #[test]
    fn chat_commands_stay_off_settings() {
        let mut s = on_thread();
        s.route = Route::Settings { page: "General" };
        assert!(!run(&mut s, "chat.newLocal", false));
        assert!(!run(&mut s, "diff.toggle", false));
        assert!(s.intents.is_empty());
    }

    #[test]
    fn diff_toggle_opens_then_closes() {
        let mut s = on_thread();
        assert!(run(&mut s, "diff.toggle", false));
        assert!(matches!(s.intents[..], [Intent::OpenDiff { .. }]));
        s.intents.clear();
        s.right_panel_open = true;
        assert!(run(&mut s, "diff.toggle", false));
        assert_eq!(s.intents, [Intent::CloseDiff]);
    }

    #[test]
    fn right_panel_close_leaves_the_key_when_nothing_is_open() {
        let mut s = on_thread();
        assert!(!run(&mut s, "rightPanel.close", false));
        s.right_panel_open = true;
        assert!(run(&mut s, "rightPanel.close", false));
        assert_eq!(s.intents, [Intent::CloseDiff]);
    }

    #[test]
    fn model_picker_toggles_and_ignores_repeats() {
        let mut s = on_thread();
        assert!(run(&mut s, "modelPicker.toggle", false));
        assert!(t3_feature_composer::model_picker_open(&s));
        assert!(run(&mut s, "modelPicker.toggle", true));
        assert!(t3_feature_composer::model_picker_open(&s));
        // An open picker keeps the right-panel keys.
        assert!(!run(&mut s, "rightPanel.toggle", false));
        assert!(run(&mut s, "modelPicker.toggle", false));
        assert!(!t3_feature_composer::model_picker_open(&s));
    }

    #[test]
    fn thread_keys_pin_settle_and_copy_the_open_thread() {
        let mut s = on_thread();
        let t1 = ThreadId("t-1".into());
        assert!(run(&mut s, "thread.pin", false));
        assert!(run(&mut s, "thread.settle", false));
        assert!(run(&mut s, "thread.copyReference", false));
        assert_eq!(
            s.intents,
            [
                Intent::PinThread {
                    thread: t1.clone(),
                    order_key: None
                },
                Intent::SettleThread(t1.clone()),
                Intent::CopyThreadReference(t1.clone()),
            ]
        );
        // A held key is taken but does nothing; a pinned, settled thread flips back.
        s.intents.clear();
        assert!(run(&mut s, "thread.pin", true));
        assert!(s.intents.is_empty());
        s.model.threads[0].pinned_at_ms = Some(1);
        s.model.threads[0].settled = true;
        run(&mut s, "thread.pin", false);
        run(&mut s, "thread.settle", false);
        assert_eq!(
            s.intents,
            [Intent::UnpinThread(t1.clone()), Intent::UnsettleThread(t1)]
        );
        // Off a thread the keys pass through.
        s.route = Route::Home;
        assert!(!run(&mut s, "thread.pin", false));
    }

    #[test]
    fn appearance_cycles_system_light_dark() {
        let mut mode = ThemeMode::System;
        let mut seen = Vec::new();
        for _ in 0..3 {
            mode = next_appearance(mode);
            seen.push(mode);
        }
        assert_eq!(seen, [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System]);
    }
}
