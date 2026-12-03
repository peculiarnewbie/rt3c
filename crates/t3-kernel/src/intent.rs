use crate::model::{ApprovalDecision, ModelSelection, ProjectId, RequestId, RunId, ThreadId};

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
}
