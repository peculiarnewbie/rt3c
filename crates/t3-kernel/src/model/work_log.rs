//! What the agent did between messages: tool calls, commands, file changes, searches and
//! reasoning, one [`WorkEntry`] each, and the summary a run of them shows when grouped.
//!
//! Upstream: `packages/client-runtime/src/work-log/presentation.ts` (`WorkLogPresentationEntry`,
//! `summarizeToolGroup`, `toolGroupSummaryKind`) and `apps/web/src/components/chat/`
//! `TimelineWorkEntryRow.logic.ts` (`workEntryIconName`, `toolGroupSummaryIconName`).
//!
//! An entry arrives already classified: whoever fills the model (the wire mapping) resolves
//! upstream's per-entry checks (`toolGroupAction`, `workEntryIconName`, output failure scans)
//! into [`WorkEntry::action`], [`WorkEntry::icon`] and [`WorkEntry::output_failed`]. What stays
//! here is the logic over several entries, so views only draw.
//!
//! Not ported: T3 Code's own MCP tools summarised by `summarizeT3ToolCalls` (a group of
//! `t3-code.*` calls reads as "Searched pull requests 2 times" upstream); here they count under
//! their [`ToolAction`] like any tool.

use super::RequestId;

/// The server's turn-item type for a work entry (`OrchestrationV2TurnItem["type"]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkItemKind {
    /// `command_execution`: a shell command.
    Command,
    /// `file_change`: an edit to one or more files.
    FileChange,
    /// `file_search`: a glob or a content search in the workspace.
    FileSearch,
    /// `web_search`.
    WebSearch,
    /// `dynamic_tool`: any other tool call (MCP, Read, browser...).
    #[default]
    DynamicTool,
    /// `reasoning`: the model's thinking; its text is in [`WorkEntry::detail`].
    Reasoning,
    /// `approval_request`: the agent asked to run something. Pending ones draw as an approval
    /// row (see [`super::PendingApproval`]).
    ApprovalRequest,
    /// `user_input_request`: the agent asked the user a question.
    UserInputRequest,
    /// `subagent`.
    Subagent,
    /// `thread_created`: the agent started another thread.
    ThreadCreated,
    /// `todo_list`.
    TodoList,
    /// `notification`.
    Notification,
    /// `system_notice`.
    SystemNotice,
    /// `error`.
    Error,
}

impl WorkItemKind {
    /// Upstream `isToolLifecycleItemType`: kinds with a running/completed lifecycle.
    pub fn is_tool_lifecycle(self) -> bool {
        matches!(
            self,
            Self::Command
                | Self::FileChange
                | Self::FileSearch
                | Self::WebSearch
                | Self::DynamicTool
                | Self::Subagent
        )
    }
}

/// Upstream `WorkLogPresentationEntry.tone`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkTone {
    Thinking,
    #[default]
    Tool,
    Info,
    Error,
}

/// Where a tool call is in its life (`toolLifecycleStatus`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkStatus {
    /// `inProgress`: still running. A run of entries with one of these draws as a live row.
    Running,
    #[default]
    Completed,
    Failed,
    /// The user declined it.
    Declined,
    /// The run was interrupted.
    Stopped,
    Idle,
}

/// What a tool call did, for counting it in a group summary (upstream `ToolGroupAction`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToolAction {
    LinkPr,
    UnlinkPr,
    ListPrs,
    WatchPr,
    UnwatchPr,
    /// Read files; counted per distinct file in [`WorkEntry::read_files`].
    Read,
    /// Changed files; counted per distinct file in [`WorkEntry::changed_files`].
    Edit,
    Command,
    ThreadCreate,
    Browser,
    Device,
    /// A file glob ("Searched files").
    FileSearch,
    /// A content search in the workspace (grep).
    CodeSearch,
    /// A web search.
    Search,
    /// Any other tool.
    #[default]
    Other,
    /// Not a tool: a status update.
    Update,
}

impl ToolAction {
    /// Upstream `summaryActionPriority`: lower is shown first when a group mixes actions.
    fn priority(self) -> u8 {
        match self {
            Self::Command | Self::Edit | Self::ThreadCreate => 0,
            Self::Other | Self::Update => 2,
            _ => 1,
        }
    }

    /// "Ran 3 commands", "Read 1 file"... (upstream `toolGroupActionLabel`).
    pub fn count_label(self, count: usize) -> String {
        // The text before the count, then the noun after it in the singular and the plural.
        let n = |before: &str, one: &str, many: &str| {
            format!("{before}{count} {}", if count == 1 { one } else { many })
        };
        match self {
            Self::LinkPr => n("Linked ", "pull request", "pull requests"),
            Self::UnlinkPr => n("Unlinked ", "pull request", "pull requests"),
            Self::WatchPr => n("Watching ", "pull request", "pull requests"),
            Self::UnwatchPr => n("Stopped watching ", "pull request", "pull requests"),
            Self::ListPrs if count == 1 => "Checked linked pull requests".into(),
            Self::ListPrs => format!("Checked linked pull requests {count} times"),
            Self::Read => n("Read ", "file", "files"),
            Self::Edit => n("Changed ", "file", "files"),
            Self::Command => n("Ran ", "command", "commands"),
            Self::ThreadCreate => n("Created ", "thread", "threads"),
            Self::Device => n("Used device controls ", "time", "times"),
            Self::Browser => n("Used browser ", "time", "times"),
            Self::Search => n("Searched the web ", "time", "times"),
            Self::FileSearch => "Searched files".into(),
            Self::CodeSearch => n("Searched code ", "time", "times"),
            Self::Other => n("Used ", "tool", "tools"),
            Self::Update => n("Received ", "update", "updates"),
        }
    }
}

/// The icon a work row or group header shows (upstream `WorkEntryIconName`). Upstream draws
/// these with lucide icons; [`WorkIcon::lucide`] names the one to use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkIcon {
    Bot,
    Brain,
    /// Upstream's own browser glyph (a window with a cursor), also used for `computer`.
    Browser,
    Check,
    ListTodo,
    CircleAlert,
    Code,
    Device,
    Eye,
    Globe,
    #[default]
    Hammer,
    MessageCircle,
    Search,
    SquarePen,
    Terminal,
    PullRequest,
    /// The T3 wordmark.
    T3Code,
    Wrench,
    X,
    Zap,
}

impl WorkIcon {
    /// The lucide icon name upstream draws (`TimelineToolActivityIcon.tsx`). `Browser`,
    /// `PullRequest` and `T3Code` are upstream's own glyphs, named here by their lucide nearest.
    pub fn lucide(self) -> &'static str {
        match self {
            Self::Bot => "bot",
            Self::Brain => "brain",
            Self::Browser => "app-window",
            Self::Check => "check",
            Self::ListTodo => "list-todo",
            Self::CircleAlert => "circle-alert",
            Self::Code => "code-xml",
            Self::Device => "smartphone",
            Self::Eye => "eye",
            Self::Globe => "globe",
            Self::Hammer => "hammer",
            Self::MessageCircle => "message-circle",
            Self::Search => "search",
            Self::SquarePen => "square-pen",
            Self::Terminal => "terminal",
            Self::PullRequest => "git-pull-request",
            Self::T3Code => "t3-code",
            Self::Wrench => "wrench",
            Self::X => "x",
            Self::Zap => "zap",
        }
    }

    /// Upstream `workToneIcon`: the fallback icon for an entry by tone.
    pub fn for_tone(tone: WorkTone) -> Self {
        match tone {
            WorkTone::Error => Self::CircleAlert,
            WorkTone::Thinking => Self::Brain,
            WorkTone::Info => Self::Check,
            WorkTone::Tool => Self::Zap,
        }
    }
}

/// An integration or app a tool call came through (upstream `ToolActivitySource`); groups
/// name it ("Used Linear integration") instead of counting its calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolSource {
    /// Groups calls of the same source.
    pub key: String,
    pub name: String,
    pub kind: ToolSourceKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolSourceKind {
    Integration,
    App,
}

/// One step of agent work in the timeline (upstream `WorkLogPresentationEntry`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorkEntry {
    pub id: String,
    /// The run it belongs to. Consecutive entries of the same run group into one row.
    pub run_id: Option<String>,
    /// The message this entry comes after in the timeline (`Message::id`); `None` puts it
    /// before the first message. Entries keep their order in `Model::work_log`.
    pub after_message: Option<String>,
    /// Unix ms; the group header shows it as its timestamp.
    pub created_at_ms: i64,
    pub kind: WorkItemKind,
    pub tone: WorkTone,
    pub status: WorkStatus,
    /// How a group counts it (upstream `toolGroupAction`).
    pub action: ToolAction,
    /// The row's icon (upstream `workEntryIconName`).
    pub icon: WorkIcon,
    /// The row's text: "Read src/login.ts", "Ran npm test", "Edited 2 files"...
    pub label: String,
    /// The text the row expands to: output, the reasoning text, an error.
    pub detail: Option<String>,
    /// The shell command, for command entries.
    pub command: Option<String>,
    /// Files an edit changed, relative to the workspace.
    pub changed_files: Vec<String>,
    /// Files a read opened, relative to the workspace.
    pub read_files: Vec<String>,
    /// The call completed but its output or exit code says it failed.
    pub output_failed: bool,
    pub source: Option<ToolSource>,
    /// For an [`WorkItemKind::ApprovalRequest`]: the request it asked. While the request is in
    /// `Model::approvals` the timeline draws the approval instead of this entry.
    pub request: Option<RequestId>,
}

impl WorkEntry {
    /// Upstream `workLogEntryIsToolLike`.
    pub fn is_tool_like(&self) -> bool {
        matches!(
            self.tone,
            WorkTone::Tool | WorkTone::Thinking | WorkTone::Error
        ) || self
            .command
            .as_deref()
            .is_some_and(|c| !c.trim().is_empty())
            || self.request.is_some()
            || self.kind.is_tool_lifecycle()
    }

    /// Whether the row shows as failed (upstream `workEntryDisplayIndicatesToolFailure`).
    pub fn shows_failure(&self) -> bool {
        self.tone == WorkTone::Error
            || matches!(self.status, WorkStatus::Failed | WorkStatus::Declined)
            || (self.output_failed && self.kind != WorkItemKind::Reasoning)
    }

    /// The files this entry touched for its action's count, if it counts files.
    fn counted_files(&self, action: ToolAction) -> &[String] {
        match action {
            ToolAction::Edit => &self.changed_files,
            ToolAction::Read => &self.read_files,
            _ => &[],
        }
    }
}

/// What kind of work a group holds, for its header icon (upstream `ToolGroupSummaryKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupKind {
    /// Every entry is a pull-request tool.
    PullRequest,
    /// Every entry has this action.
    Action(ToolAction),
    DynamicTool,
    /// Only reasoning.
    Reasoning,
    AgentTool,
    ToneTool,
    Mixed,
}

impl GroupKind {
    /// Upstream `toolGroupSummaryIconName`.
    pub fn icon(self) -> WorkIcon {
        match self {
            Self::PullRequest => WorkIcon::PullRequest,
            Self::Action(action) => match action {
                ToolAction::LinkPr
                | ToolAction::UnlinkPr
                | ToolAction::ListPrs
                | ToolAction::WatchPr
                | ToolAction::UnwatchPr => WorkIcon::PullRequest,
                ToolAction::Read => WorkIcon::Eye,
                ToolAction::Edit => WorkIcon::SquarePen,
                ToolAction::Command => WorkIcon::Terminal,
                ToolAction::ThreadCreate => WorkIcon::T3Code,
                ToolAction::Browser => WorkIcon::Browser,
                ToolAction::Device => WorkIcon::Device,
                ToolAction::Search => WorkIcon::Globe,
                ToolAction::FileSearch | ToolAction::CodeSearch => WorkIcon::Search,
                ToolAction::Other => WorkIcon::Wrench,
                ToolAction::Update => WorkIcon::Hammer,
            },
            Self::DynamicTool => WorkIcon::Hammer,
            Self::Reasoning => WorkIcon::Brain,
            Self::AgentTool => WorkIcon::Bot,
            Self::ToneTool => WorkIcon::Zap,
            Self::Mixed => WorkIcon::Hammer,
        }
    }
}

/// A group's header text and whether it shows a failure (upstream `summarizeToolGroup`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupSummary {
    pub summary: String,
    pub has_failure: bool,
}

/// An approval answers another step in the group; counting it would add a phantom "used 1 tool".
fn summarized_steps<'a>(entries: &[&'a WorkEntry]) -> Vec<&'a WorkEntry> {
    let steps: Vec<_> = entries
        .iter()
        .copied()
        .filter(|e| e.kind != WorkItemKind::ApprovalRequest)
        .collect();
    if steps.is_empty() {
        entries.to_vec()
    } else {
        steps
    }
}

/// Upstream `toolGroupActionCount`: edits and reads count distinct files (plus entries that name
/// none), everything else counts entries.
fn action_count(action: ToolAction, entries: &[&WorkEntry]) -> usize {
    if !matches!(action, ToolAction::Edit | ToolAction::Read) {
        return entries.len();
    }
    let mut files: Vec<&str> = Vec::new();
    let mut without_files = 0;
    for entry in entries {
        let named = entry.counted_files(action);
        if named.is_empty() {
            without_files += 1;
        }
        for file in named {
            if !files.contains(&file.as_str()) {
                files.push(file);
            }
        }
    }
    files.len() + without_files
}

/// "a", "a and b", "a, b, and c" (upstream `joinClauses`).
pub(crate) fn join_clauses(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// The header of a group of work entries: "Ran 2 commands and changed 3 files".
pub fn summarize_tool_group(entries: &[&WorkEntry]) -> GroupSummary {
    let tools: Vec<&WorkEntry> = entries
        .iter()
        .copied()
        .filter(|e| e.kind != WorkItemKind::Reasoning)
        .collect();
    if !entries.is_empty() && tools.is_empty() {
        let summary = if entries.len() == 1 {
            "Thought".to_string()
        } else {
            format!("Thought (×{})", entries.len())
        };
        return GroupSummary {
            summary,
            has_failure: false,
        };
    }
    let steps = summarized_steps(&tools);

    // Insertion-ordered groups by action, and the integrations calls came through.
    let mut groups: Vec<(ToolAction, Vec<&WorkEntry>)> = Vec::new();
    let mut sources: Vec<&ToolSource> = Vec::new();
    for entry in &steps {
        if let Some(source) = &entry.source {
            if !sources.iter().any(|s| s.key == source.key) {
                sources.push(source);
            }
            continue;
        }
        match groups.iter_mut().find(|(a, _)| *a == entry.action) {
            Some((_, members)) => members.push(entry),
            None => groups.push((entry.action, vec![entry])),
        }
    }

    struct Part {
        index: usize,
        count: usize,
        priority: u8,
        label: String,
        failed: usize,
    }
    let parts: Vec<Part> = groups
        .iter()
        .enumerate()
        .map(|(index, (action, members))| Part {
            index,
            count: members.len(),
            priority: action.priority(),
            label: action.count_label(action_count(*action, members)),
            failed: members.iter().filter(|e| e.shows_failure()).count(),
        })
        .collect();
    let mut selected: Vec<&Part> = parts.iter().collect();
    selected.sort_by_key(|p| (p.priority, p.index));
    selected.truncate(2);
    selected.sort_by_key(|p| p.index);

    let mut labels: Vec<String> = selected.iter().map(|p| p.label.clone()).collect();
    if !sources.is_empty() {
        let mut names: Vec<String> = Vec::new();
        for source in &sources {
            if !names.contains(&source.name) {
                names.push(source.name.clone());
            }
        }
        let joined = join_clauses(&names);
        let all_integrations = sources
            .iter()
            .all(|s| s.kind == ToolSourceKind::Integration);
        labels.insert(
            0,
            match (all_integrations, names.len()) {
                (true, 1) => format!("Used {joined} integration"),
                (true, _) => format!("Used {joined} integrations"),
                (false, _) => format!("Used {joined}"),
            },
        );
    }
    let sourced = steps.iter().filter(|e| e.source.is_some()).count();
    let shown: usize = selected.iter().map(|p| p.count).sum();
    let remaining = steps.len().saturating_sub(sourced + shown);
    if remaining > 0 {
        labels.push(if remaining == 1 {
            "Performed 1 other action".into()
        } else {
            format!("Performed {remaining} other actions")
        });
    }
    let sentence: Vec<String> = labels
        .into_iter()
        .enumerate()
        .map(|(i, label)| if i == 0 { label } else { lower_first(&label) })
        .collect();
    GroupSummary {
        summary: join_clauses(&sentence),
        has_failure: parts.iter().any(|p| p.failed > 0),
    }
}

fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Upstream `toolGroupSummaryKind`: what a group holds, for its header icon.
pub fn tool_group_kind(entries: &[&WorkEntry]) -> GroupKind {
    let tools: Vec<&WorkEntry> = entries
        .iter()
        .copied()
        .filter(|e| e.kind != WorkItemKind::Reasoning)
        .collect();
    if !entries.is_empty() && tools.is_empty() {
        return GroupKind::Reasoning;
    }
    let steps = summarized_steps(&tools);
    if !steps.is_empty() && steps.iter().all(|e| e.icon == WorkIcon::PullRequest) {
        return GroupKind::PullRequest;
    }
    let Some(first) = steps.first() else {
        return GroupKind::Mixed;
    };
    if steps.iter().any(|e| e.action != first.action) {
        return GroupKind::Mixed;
    }
    if first.action != ToolAction::Other {
        return GroupKind::Action(first.action);
    }
    let fallback = |e: &WorkEntry| {
        if e.kind == WorkItemKind::DynamicTool {
            GroupKind::DynamicTool
        } else if e.kind == WorkItemKind::Subagent || e.tone == WorkTone::Thinking {
            GroupKind::AgentTool
        } else if e.tone == WorkTone::Tool {
            GroupKind::ToneTool
        } else {
            GroupKind::Action(ToolAction::Other)
        }
    };
    let kind = fallback(first);
    if steps.iter().all(|e| fallback(e) == kind) {
        kind
    } else {
        GroupKind::Mixed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, kind: WorkItemKind, action: ToolAction) -> WorkEntry {
        WorkEntry {
            id: id.into(),
            kind,
            action,
            label: id.into(),
            ..WorkEntry::default()
        }
    }

    fn read(id: &str, path: &str) -> WorkEntry {
        WorkEntry {
            read_files: vec![path.into()],
            ..entry(id, WorkItemKind::DynamicTool, ToolAction::Read)
        }
    }

    fn summary(entries: &[WorkEntry]) -> String {
        summarize_tool_group(&entries.iter().collect::<Vec<_>>()).summary
    }

    fn kind(entries: &[WorkEntry]) -> GroupKind {
        tool_group_kind(&entries.iter().collect::<Vec<_>>())
    }

    // presentation.test.ts: "distinguishes saved file globs from content searches in a tool
    // group" (the glob/grep split happens when the entry is classified, so `action` carries it).
    #[test]
    fn file_globs_and_content_searches() {
        let glob = entry("glob", WorkItemKind::FileSearch, ToolAction::FileSearch);
        let grep = entry("grep", WorkItemKind::FileSearch, ToolAction::CodeSearch);
        assert_eq!(
            kind(std::slice::from_ref(&glob)),
            GroupKind::Action(ToolAction::FileSearch)
        );
        assert_eq!(
            kind(std::slice::from_ref(&grep)),
            GroupKind::Action(ToolAction::CodeSearch)
        );
        assert_eq!(
            summary(&[glob, grep]),
            "Searched files and searched code 1 time"
        );
    }

    // presentation.test.ts: "counts a file read in several chunks once, as edits do".
    #[test]
    fn read_in_chunks_counts_once() {
        let reads = [
            read("a1", "/repo/src/a.ts"),
            read("a2", "/repo/src/a.ts"),
            read("b", "/repo/src/b.ts"),
        ];
        assert_eq!(summary(&reads), "Read 2 files");
    }

    // presentation.test.ts: "counts filenames that differ only by trailing whitespace as
    // separate files".
    #[test]
    fn trailing_whitespace_names_differ() {
        let reads = [
            read("a", "report.txt"),
            read("b", "report.txt "),
            read("c", "report.txt "),
        ];
        assert_eq!(summary(&reads), "Read 2 files");
    }

    fn approval() -> WorkEntry {
        WorkEntry {
            request: Some(RequestId("r-1".into())),
            ..entry("approval", WorkItemKind::ApprovalRequest, ToolAction::Other)
        }
    }

    // presentation.test.ts: "does not count the approval for a step as a tool of its own".
    #[test]
    fn approval_is_not_a_tool_of_its_own() {
        let command = WorkEntry {
            command: Some("pwd".into()),
            ..entry("command", WorkItemKind::Command, ToolAction::Command)
        };
        let both = [command, approval()];
        assert_eq!(summary(&both), "Ran 1 command");
        assert_eq!(kind(&both), GroupKind::Action(ToolAction::Command));
    }

    // presentation.test.ts: "still summarizes a group that only holds an approval".
    #[test]
    fn approval_alone() {
        assert_eq!(summary(&[approval()]), "Used 1 tool");
    }

    #[test]
    fn reasoning_only() {
        let thought = entry("t", WorkItemKind::Reasoning, ToolAction::Other);
        assert_eq!(summary(std::slice::from_ref(&thought)), "Thought");
        assert_eq!(
            summary(&[thought.clone(), thought.clone(), thought]),
            "Thought (×3)"
        );
    }

    #[test]
    fn two_actions_by_priority_and_the_rest_as_other_actions() {
        let entries = [
            read("r", "a.ts"),
            entry("s", WorkItemKind::WebSearch, ToolAction::Search),
            WorkEntry {
                changed_files: vec!["a.ts".into(), "b.ts".into()],
                ..entry("e", WorkItemKind::FileChange, ToolAction::Edit)
            },
            entry("c", WorkItemKind::Command, ToolAction::Command),
        ];
        assert_eq!(
            summary(&entries),
            "Changed 2 files, ran 1 command, and performed 2 other actions"
        );
        assert_eq!(kind(&entries), GroupKind::Mixed);
    }

    #[test]
    fn integrations_lead_the_summary() {
        let linear = ToolSource {
            key: "linear".into(),
            name: "Linear".into(),
            kind: ToolSourceKind::Integration,
        };
        let entries = [
            WorkEntry {
                source: Some(linear.clone()),
                ..entry("l1", WorkItemKind::DynamicTool, ToolAction::Other)
            },
            WorkEntry {
                source: Some(linear),
                ..entry("l2", WorkItemKind::DynamicTool, ToolAction::Other)
            },
            entry("c", WorkItemKind::Command, ToolAction::Command),
        ];
        assert_eq!(
            summary(&entries),
            "Used Linear integration and ran 1 command"
        );
    }

    #[test]
    fn failure_marks_the_group() {
        let failed = WorkEntry {
            status: WorkStatus::Failed,
            ..entry("c", WorkItemKind::Command, ToolAction::Command)
        };
        let ok = entry("d", WorkItemKind::Command, ToolAction::Command);
        let group = summarize_tool_group(&[&ok, &failed]);
        assert_eq!(group.summary, "Ran 2 commands");
        assert!(group.has_failure);
        assert!(!summarize_tool_group(&[&ok]).has_failure);
    }

    #[test]
    fn other_tools_fall_back_by_item_kind() {
        let tool = entry("t", WorkItemKind::DynamicTool, ToolAction::Other);
        assert_eq!(kind(std::slice::from_ref(&tool)), GroupKind::DynamicTool);
        assert_eq!(GroupKind::DynamicTool.icon(), WorkIcon::Hammer);
        let agent = entry("a", WorkItemKind::Subagent, ToolAction::Other);
        assert_eq!(kind(&[tool, agent]), GroupKind::Mixed);
    }
}
