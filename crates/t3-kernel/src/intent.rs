use crate::ThreadPanelPresentation;
use crate::model::{
    ApprovalDecision, GitQuickActionKind, ModelSelection, ProjectId, RequestId, RunId, ThreadId,
};

/// A change a feature asks for. The app runtime turns intents into RPCs or local state changes,
/// so features stay free of networking and stay testable from fixtures.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    SelectThread(ThreadId),
    NewThread {
        project: ProjectId,
    },
    SendMessage {
        thread: ThreadId,
        text: String,
    },
    StopTurn(ThreadId),
    OpenSettings,
    CloseSettings,
    ToggleSidebar,
    ToggleRightPanel,
    /// Settings → Appearance: light, dark or follow the system.
    SetTheme(crate::ThemeMode),
    /// Answer a pending approval with one of its options' decision.
    RespondToApproval {
        thread: ThreadId,
        request: RequestId,
        decision: ApprovalDecision,
    },
    /// Run `thread` on another model. `thread: None` sets the new-thread composer's model.
    SelectModel {
        thread: Option<ThreadId>,
        selection: ModelSelection,
    },
    /// Star or unstar a model in the picker.
    ToggleFavoriteModel(ModelSelection),
    /// Open the right panel on the diff of `turn` (`None`: the latest turn), showing `file`
    /// (`None`: from the top). Sets [`crate::AppState::diff`].
    OpenDiff {
        turn: Option<RunId>,
        file: Option<String>,
    },
    /// Close the diff panel.
    CloseDiff,
    /// Show another turn's diff (`None`: the latest); clears the selected file.
    SelectDiffTurn(Option<RunId>),
    /// Scroll the diff to a file (`None`: none selected).
    SelectDiffFile(Option<String>),
    /// The header's thread details toggle: flips `thread`'s card in `presentation` (upstream
    /// `toggleThreadPanel`).
    ToggleThreadPanel {
        thread: ThreadId,
        presentation: ThreadPanelPresentation,
    },
    /// Opens or closes `thread`'s card in `presentation` (upstream `setThreadPanelOpen`), as a
    /// popover card's outside press or Escape does.
    SetThreadPanelOpen {
        thread: ThreadId,
        presentation: ThreadPanelPresentation,
        open: bool,
    },
    /// Thread details → Open in: open the thread's folder in `editor` (an `EditorId`, such as
    /// `cursor`). Upstream `shellEnvironment.openInEditor`.
    OpenInEditor { thread: ThreadId, editor: String },
    /// Thread details → Add project script: upstream opens the script editor dialog.
    AddProjectScript { project: ProjectId },
    /// Thread details → run a project script (`script` is its id) in the thread's terminal.
    RunProjectScript {
        thread: ThreadId,
        project: ProjectId,
        script: String,
    },
    /// Thread details → the git quick action (`resolve_quick_action`'s kind), such as Publish
    /// repository.
    RunGitQuickAction {
        thread: ThreadId,
        action: GitQuickActionKind,
    },
    /// Thread details → Changes: open the right panel on the thread's uncommitted or branch
    /// changes (upstream `openChangesFromThreadPanel`).
    OpenChanges(ThreadId),

    // Thread actions: the sidebar row's hover controls and context menu, drag-to-reorder and
    // the `thread.*` keys. Each is applied to `s.model` at once where upstream shows it at once
    // (`apply_thread_action`), then sent to the server. Named after upstream's commands
    // (`useThreadActions.ts`); the server command each sends is on its variant.
    /// Pin thread (`thread.pin`). `order_key: None` places it at the top of the Pinned section
    /// (the shell picks the key, as upstream's `topOfPinnedRunOrderKey`); a drop passes the key
    /// its plan chose. Pinning also wakes and un-settles it.
    PinThread {
        thread: ThreadId,
        order_key: Option<String>,
    },
    /// Unpin thread (`thread.unpin`).
    UnpinThread(ThreadId),
    /// Settle thread (`thread.settle`): moves it to the Settled shelf; also unpins and wakes it.
    /// A thread that runs or waits on the user shows as settled only once the server accepts.
    SettleThread(ThreadId),
    /// Un-settle thread (`thread.unsettle`, reason `user`): back to the inbox, and auto-settle
    /// leaves it alone until it does something.
    UnsettleThread(ThreadId),
    /// Snooze until `until_ms` (`thread.snooze`); take it from a [`crate::SnoozePreset`]
    /// (`snoozed_until_ms`) or [`crate::resolve_custom_snooze`]. Ignored when
    /// [`crate::can_snooze`] says no; a past time is sent but not shown.
    SnoozeThread { thread: ThreadId, until_ms: i64 },
    /// Wake thread (`thread.unsnooze`, reason `user`).
    UnsnoozeThread(ThreadId),
    /// Rename thread (`thread.metadata.update` with `title`): trimmed; an empty or unchanged
    /// title does nothing (upstream warns "Thread title cannot be empty").
    RenameThread { thread: ThreadId, title: String },
    /// Regenerate title (`thread.metadata.update` with `regenerateTitle: true`).
    RegenerateThreadTitle(ThreadId),
    /// Mark unread (`thread.mark-unread`): only for a finished run that wasn't stopped
    /// ([`crate::can_mark_thread_unread`]).
    MarkThreadUnread(ThreadId),
    /// Archive thread (`thread.archive`): leaves the sidebar; the open thread goes Home. Refused
    /// while it runs ([`crate::can_archive_thread`]).
    ArchiveThread(ThreadId),
    /// Delete (`thread.delete`). Upstream asks first by default (`confirmThreadDelete`): show
    /// the confirmation, then send this.
    DeleteThread(ThreadId),
    /// A new place in the Pinned section (`thread.pin.reorder`); from
    /// [`crate::ThreadDropPlan::intents`].
    ReorderPinnedThread { thread: ThreadId, order_key: String },
    /// A new place in the Active section (`thread.active.reorder`); from
    /// [`crate::ThreadDropPlan::intents`].
    ReorderActiveThread { thread: ThreadId, order_key: String },
    /// Copy → Path: the thread's worktree, else its project's folder. No server command.
    CopyThreadPath(ThreadId),
    /// Copy → Branch. No server command.
    CopyThreadBranch(ThreadId),
    /// Copy → Thread, and the `thread.copyReference` key: a link that opens the thread from
    /// anywhere ([`crate::thread_reference_link`]). No server command.
    CopyThreadReference(ThreadId),
    /// Copy → Thread ID. No server command.
    CopyThreadId(ThreadId),
    /// The sidebar search field's text; `""` clears it. Sets
    /// [`crate::AppState::sidebar_search`] and asks the server for message matches
    /// (`orchestration.searchThreads`, into [`crate::Model::thread_search`]).
    SetSidebarSearch(String),
}

impl Intent {
    /// The thread a thread action acts on (`None` for every other intent).
    pub fn thread_action_target(&self) -> Option<&ThreadId> {
        use Intent::*;
        match self {
            PinThread { thread, .. }
            | SnoozeThread { thread, .. }
            | RenameThread { thread, .. }
            | ReorderPinnedThread { thread, .. }
            | ReorderActiveThread { thread, .. } => Some(thread),
            UnpinThread(thread)
            | SettleThread(thread)
            | UnsettleThread(thread)
            | UnsnoozeThread(thread)
            | RegenerateThreadTitle(thread)
            | MarkThreadUnread(thread)
            | ArchiveThread(thread)
            | DeleteThread(thread)
            | CopyThreadPath(thread)
            | CopyThreadBranch(thread)
            | CopyThreadReference(thread)
            | CopyThreadId(thread) => Some(thread),
            _ => None,
        }
    }
}
