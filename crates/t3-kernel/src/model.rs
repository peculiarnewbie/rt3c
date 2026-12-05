//! What the server has told us, shaped for views. Filled from fixtures today and from the live
//! connection once `t3-wire` lands. Features read it and never write it.
//!
//! Per-thread detail (messages, work log, approvals, turn diffs) is the selected thread's only.

mod approval;
mod approval_text;
mod diff;
mod diff_order;
mod git_status;
mod local_time;
pub mod palette_search;
mod model_search;
mod provider;
mod snooze;
mod thread_actions;
mod thread_drop;
mod thread_order;
mod thread_search;
mod thought;
mod thread_details;
mod timeline;
mod unicode_sets;
mod work_log;
mod working;

pub use approval::*;
pub use approval_text::*;
pub use diff::*;
pub use git_status::*;
pub use local_time::*;
pub use snooze::*;
pub use thread_actions::*;
pub use thread_drop::*;
pub use thread_order::*;
pub use thread_search::*;
pub use thread_details::*;
pub use diff_order::{diff_file_tree_positions, order_diff_files_for_review};
pub use model_search::{SearchableModel, rank_model_search, score_model_search};
pub use provider::*;
pub use thought::live_thought_line;
pub use timeline::{TimelineItem, WorkGroup, WorkShape, timeline};
pub use work_log::*;
pub use working::*;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProjectId(pub String);

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThreadId(pub String);

/// A request the agent made of the user, such as an approval (`RuntimeRequestId`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RequestId(pub String);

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
    /// When the user last un-settled it (`unsettledAt`); with [`Thread::created_at_ms`] it
    /// anchors an unarranged thread in the Active order ([`active_thread_sort_key`]).
    pub unsettled_at_ms: Option<i64>,
    /// When it was created (`createdAt`).
    pub created_at_ms: i64,
    /// When the current snooze began (`snoozedAt`); a question asked after it wakes the thread.
    pub snoozed_at_ms: Option<i64>,
    /// Its place in the Pinned section (`pinOrderKey`); `None` sorts after keyed threads, newest
    /// first. See [`sort_pinned_threads_by_order_key`].
    pub pin_order_key: Option<String>,
    /// Its place in the Active section (`activeOrderKey`); `None` takes an implied key from its
    /// creation or un-settling. See [`sort_active_threads_by_order_key`].
    pub active_order_key: Option<String>,
    /// The latest run was interrupted or cancelled, so it can't be marked unread (upstream
    /// `canMarkLatestRunUnread`).
    pub latest_run_stopped: bool,
    /// The id of the environment the thread runs in (`environmentId`), for thread links.
    pub environment_id: String,
    /// The label of the environment the thread runs in (`environment.label` of its server).
    pub environment_label: String,
    /// The environment's machine kind (`EnvironmentMachineKind`): `server`, `cloud`, `linux`,
    /// `desktop`, `laptop`, `mac-mini` or `mac-studio`.
    pub environment_machine: String,
    /// The provider driver running the thread (`ProviderDriverKind`), such as `codex`,
    /// `claudeAgent` or `devReplay`.
    pub provider: String,
    /// The model the thread runs, picked in the composer; `None` uses the default
    /// ([`Model::selected_model`]).
    pub model: Option<ModelSelection>,
    /// The thread's own worktree (`worktreePath`); `None` runs in the project folder.
    pub worktree_path: Option<String>,
    /// When the running turn's work started (upstream `resolveThreadWorkingStartedAt`: the live
    /// activity run's `workStartedAt ?? startedAt ?? requestedAt`); `None` while no turn runs.
    /// The timeline's "Working for …" row counts from it.
    pub turn_started_at_ms: Option<i64>,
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
    /// The selected thread's work between messages, in order; [`Model::timeline`] places and
    /// groups it.
    pub work_log: Vec<WorkEntry>,
    /// Approvals the selected thread waits on, oldest first. The composer answers the first.
    pub approvals: Vec<PendingApproval>,
    /// The selected thread's turns that changed files, newest first (the diff panel's turn
    /// list; the first is "Latest turn").
    pub turn_diffs: Vec<TurnDiff>,
    /// Every provider the server knows, in the picker's order, disabled ones included.
    pub providers: Vec<ProviderInstance>,
    /// Wall-clock "now" in Unix ms, fixed in fixtures so snapshots are stable.
    pub now_ms: i64,
    /// The selected thread's checkout (`subscribeVcsStatus` on its worktree or project folder);
    /// `None` until the server reports it.
    pub git_status: Option<GitStatus>,
    /// The editors the server can open a folder in (`ServerConfig.availableEditors`, `EditorId`
    /// strings such as `cursor`).
    pub available_editors: Vec<String>,
    /// Each project's scripts (`OrchestrationProjectShell.scripts`), by project.
    pub project_scripts: Vec<(ProjectId, Vec<ProjectScript>)>,
    /// The user's time zone, for snooze times ([`resolve_snooze_presets`]). UTC in fixtures; the
    /// shell fills the system zone when it connects to a server.
    pub local_zone: LocalZone,
    /// The server's message matches for the sidebar search (`orchestration.searchThreads`), for
    /// the query they answer; `None` until one arrives. Pass `threads` to
    /// [`search_sidebar_threads`] when `query` is still [`crate::AppState::sidebar_search`].
    pub thread_search: Option<ThreadSearchResults>,
}

/// The server's answer to a sidebar message search.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadSearchResults {
    /// The query as sent (trimmed).
    pub query: String,
    /// Threads whose messages match, best first.
    pub threads: Vec<ThreadId>,
}

impl Model {
    pub fn project(&self, id: &ProjectId) -> Option<&Project> {
        self.projects.iter().find(|p| &p.id == id)
    }

    pub fn thread(&self, id: &ThreadId) -> Option<&Thread> {
        self.threads.iter().find(|t| &t.id == id)
    }

    pub fn provider(&self, id: &ProviderInstanceId) -> Option<&ProviderInstance> {
        self.providers.iter().find(|p| &p.id == id)
    }

    /// The model `thread` runs, or for `None` (a new thread's composer) the default: the first
    /// ready provider's default model, else its first model.
    pub fn selected_model(
        &self,
        thread: Option<&ThreadId>,
    ) -> Option<(&ProviderInstance, &ProviderModel)> {
        if let Some(selection) = thread.and_then(|t| self.thread(t)?.model.as_ref()) {
            let provider = self.provider(&selection.provider)?;
            return Some((provider, provider.model(&selection.model)?));
        }
        let provider = self.providers.iter().find(|p| p.enabled && p.ready)?;
        let model = provider
            .models
            .iter()
            .find(|m| m.default)
            .or(provider.models.first())?;
        Some((provider, model))
    }

    /// The selected thread's timeline rows; see [`timeline`].
    pub fn timeline(&self) -> Vec<TimelineItem> {
        timeline(self)
    }

    pub fn turn_diff(&self, run: &RunId) -> Option<&TurnDiff> {
        self.turn_diffs.iter().find(|t| &t.run == run)
    }

    /// `project`'s scripts (none for a project the server sent none for).
    pub fn scripts_of(&self, project: &ProjectId) -> &[ProjectScript] {
        self.project_scripts
            .iter()
            .find(|(id, _)| id == project)
            .map_or(&[], |(_, scripts)| scripts.as_slice())
    }

    pub fn threads_in<'a>(&'a self, project: &'a ProjectId) -> impl Iterator<Item = &'a Thread> {
        self.threads.iter().filter(move |t| &t.project == project)
    }
}
