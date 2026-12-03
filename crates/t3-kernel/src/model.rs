//! What the server has told us, shaped for views. Filled from fixtures today and from the live
//! connection once `t3-wire` lands. Features read it and never write it.

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProjectId(pub String);

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThreadId(pub String);

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub path: String,
}

/// What a thread is doing, as upstream's `resolveSidebarThreadStatus`
/// (`apps/web/src/components/Sidebar.logic.ts`) sums it up from the server's thread shell
/// (pending requests, runtime status, connection). Upstream's name is given for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThreadStatus {
    /// `ready`: nothing running and nothing asked of the user.
    #[default]
    Idle,
    /// `working`: a run is queued, starting or running.
    Running,
    /// `input`: the agent asked the user a question.
    NeedsInput,
    /// `failed`: the runtime failed. Dated by [`Thread::completed_at_ms`]; once the user has
    /// opened the thread since, the sidebar shows it as settled to ready.
    Failed,
    /// `approval`: a tool call waits for the user's approval.
    Approval,
    /// `request`: a guest's message waits for the owner.
    Request,
    /// `preparing`: setting up a worktree before the first run.
    Preparing,
    /// `waiting`: the run waits on another thread or on background work.
    Waiting,
    /// `limited`: stopped by a usage limit.
    Limited,
    /// `connecting`: the thread's environment is not connected yet.
    Connecting,
    /// `reconnecting`: the environment's connection dropped and is coming back.
    Reconnecting,
    /// `offline`: the environment cannot be reached.
    Offline,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thread {
    pub id: ThreadId,
    pub project: ProjectId,
    pub title: String,
    pub status: ThreadStatus,
    /// Unix milliseconds of the last activity, for sorting and relative times (upstream
    /// `resolveThreadActivityTimestamp`).
    pub updated_at_ms: i64,
    pub branch: Option<String>,
    /// When the latest run ended (`latestRun.completedAt`); `None` while it runs or before any.
    pub completed_at_ms: Option<i64>,
    /// When the user last opened the thread (`lastVisitedAt`). A run that ended after it is
    /// unseen, which the sidebar shows as Done.
    pub last_visited_at_ms: Option<i64>,
    /// When the thread was pinned (`pinnedAt`); pinned threads lead the sidebar.
    pub pinned_at_ms: Option<i64>,
    /// When a snooze ends (`snoozedUntil`). `i64::MAX`-like far-future values are "until woken
    /// by hand" (upstream `INDEFINITE_SNOOZE_UNTIL`, 9999-12-31).
    pub snoozed_until_ms: Option<i64>,
    /// The user (or the server's automatic settlement) settled the thread
    /// (`settledOverride === "settled"`); it moves to the Settled shelf.
    pub settled: bool,
    /// When it settled (`settledAt`), for the Settled shelf's order and time.
    pub settled_at_ms: Option<i64>,
    /// The label of the environment the thread runs in (`environment.label` of its server).
    pub environment_label: String,
    /// The environment's machine kind (`EnvironmentMachineKind`): `server`, `cloud`, `linux`,
    /// `desktop`, `laptop`, `mac-mini` or `mac-studio`.
    pub environment_machine: String,
    /// The provider driver running the thread (`ProviderDriverKind`), such as `codex`,
    /// `claudeAgent` or `devReplay`.
    pub provider: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageRole {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub id: String,
    pub role: MessageRole,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub projects: Vec<Project>,
    pub threads: Vec<Thread>,
    /// Messages of the selected thread only.
    pub messages: Vec<Message>,
    /// Wall-clock "now" in Unix ms, fixed in fixtures so snapshots are stable.
    pub now_ms: i64,
}

impl Model {
    pub fn project(&self, id: &ProjectId) -> Option<&Project> {
        self.projects.iter().find(|p| &p.id == id)
    }

    pub fn thread(&self, id: &ThreadId) -> Option<&Thread> {
        self.threads.iter().find(|t| &t.id == id)
    }

    pub fn threads_in<'a>(&'a self, project: &'a ProjectId) -> impl Iterator<Item = &'a Thread> {
        self.threads.iter().filter(move |t| &t.project == project)
    }
}
