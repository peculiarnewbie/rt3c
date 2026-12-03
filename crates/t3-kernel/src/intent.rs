use crate::model::{ProjectId, ThreadId};

/// A change a feature asks for. The app runtime turns intents into RPCs or local state changes,
/// so features stay free of networking and stay testable from fixtures.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    SelectThread(ThreadId),
    NewThread { project: ProjectId },
    SendMessage { thread: ThreadId, text: String },
    StopTurn(ThreadId),
    OpenSettings,
    CloseSettings,
    ToggleSidebar,
    ToggleRightPanel,
}
